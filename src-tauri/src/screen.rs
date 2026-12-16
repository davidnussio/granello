//! Lo schermo intero in un'immagine, per il pulsante della schermata. Si usa ScreenCaptureKit
//! (macOS 14 e successivi), che lascia Granello fuori dall'immagine senza nasconderlo: in call
//! la finestra non sparisce e il cursore resta dov'era. Su macOS 13 resta `screencapture`.

use anyhow::Result;
use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{AnyThread, Message};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGError, CGGetDisplaysWithPoint, CGImage, CGMainDisplayID, CGWindowListCopyWindowInfo, CGWindowListOption};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSString};
use objc2_screen_capture_kit::{SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

/// Il lato più lungo dell'immagine, in pixel: il testo di una slide resta nitido e un monitor
/// 5K o 6K non produce un file oltre il limite degli allegati.
const MAX_SIDE: f64 = 3840.0;
const TIMEOUT: Duration = Duration::from_secs(15);

/// Una finestra sullo schermo, per quel che serve a scegliere il monitor.
struct Window {
    pid: i32,
    layer: i32,
    alpha: f64,
    frame: CGRect,
}

/// true se questo macOS sa catturare lo schermo senza nascondere Granello.
pub fn available() -> bool {
    AnyClass::get(c"SCScreenshotManager").is_some()
}

/// Le finestre visibili, dalla più vicina a chi guarda. Non serve alcun permesso: si leggono
/// solo posizione e processo, mai il titolo.
fn windows() -> Vec<Window> {
    let options = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(options, 0) else {
        return Vec::new();
    };
    // SAFETY: CFArray e NSArray sono lo stesso oggetto (toll-free bridging), e la documentazione
    // garantisce un elenco di dizionari con chiavi stringa.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*CFRetained::as_ptr(&list).as_ptr().cast() };
    list.iter()
        .filter_map(|w| {
            let number = |key: &str| w.objectForKey(&NSString::from_str(key))?.downcast::<NSNumber>().ok().map(|n| n.as_f64());
            let bounds = w.objectForKey(&NSString::from_str("kCGWindowBounds"))?.downcast::<NSDictionary>().ok()?;
            let side = |key: &str| bounds.objectForKey(&NSString::from_str(key))?.downcast::<NSNumber>().ok().map(|n| n.as_f64());
            Some(Window {
                pid: number("kCGWindowOwnerPID")? as i32,
                layer: number("kCGWindowLayer")? as i32,
                alpha: number("kCGWindowAlpha").unwrap_or(1.0),
                frame: CGRect {
                    origin: CGPoint { x: side("X")?, y: side("Y")? },
                    size: CGSize { width: side("Width")?, height: side("Height")? },
                },
            })
        })
        .collect()
}

/// Il centro della prima finestra di un'altra app, saltando barre, pannelli e finestrelle: è
/// quella usata prima di tornare su Granello (la call, le slide).
fn front_point(windows: &[Window], own: i32) -> Option<CGPoint> {
    windows
        .iter()
        .find(|w| w.pid != own && w.layer == 0 && w.alpha > 0.0 && w.frame.size.width >= 200.0 && w.frame.size.height >= 150.0)
        .map(|w| CGPoint { x: w.frame.origin.x + w.frame.size.width / 2.0, y: w.frame.origin.y + w.frame.size.height / 2.0 })
}

/// Il monitor da catturare: quello della finestra che si stava usando, altrimenti il principale.
pub fn target_display() -> u32 {
    let Some(point) = front_point(&windows(), std::process::id() as i32) else {
        return CGMainDisplayID();
    };
    let (mut display, mut count) = (0u32, 0u32);
    // SAFETY: i due puntatori sono validi e c'è posto per l'unico monitor richiesto.
    let found = unsafe { CGGetDisplaysWithPoint(point, 1, &mut display, &mut count) };
    if found == CGError::Success && count > 0 {
        display
    } else {
        CGMainDisplayID()
    }
}

/// Le dimensioni in pixel dell'immagine: quelle dello schermo, ridotte se superano `MAX_SIDE`.
fn pixels(points: CGSize, scale: f64) -> (usize, usize) {
    let (w, h) = (points.width * scale, points.height * scale);
    let fit = (MAX_SIDE / w.max(h)).min(1.0);
    ((w * fit).round() as usize, (h * fit).round() as usize)
}

fn failed(error: *mut NSError) -> anyhow::Error {
    // SAFETY: ScreenCaptureKit passa un NSError valido oppure null.
    let code = unsafe { error.as_ref() }.map(|e| e.code());
    log::warn!("schermata: ScreenCaptureKit ha risposto con l'errore {code:?}");
    tra!(
        "Non riesco a catturare lo schermo. Riprova, oppure fai la schermata con ⌘⇧⌃4 e incollala nella nota.",
        "Could not capture the screen. Try again, or take the screenshot with ⌘⇧⌃4 and paste it into the note."
    )
}

fn write_png(image: &CGImage, target: &Path) -> Result<()> {
    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    // SAFETY: nessuna proprietà, quindi nessun valore di tipo sbagliato.
    let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
    let png = png.ok_or_else(|| failed(std::ptr::null_mut()))?;
    std::fs::write(target, png.to_vec())?;
    Ok(())
}

/// Cattura il monitor `display`, senza Granello e senza il cursore, e lo scrive in `target`.
/// Blocca il thread finché l'immagine non è scritta.
pub fn capture(display: u32, target: &Path) -> Result<()> {
    let (tx, rx) = mpsc::channel::<Result<()>>();
    let target = target.to_path_buf();
    let on_content = RcBlock::new(move |content: *mut SCShareableContent, error: *mut NSError| {
        // SAFETY: il contenuto è valido per la durata della chiamata, oppure null con un errore.
        let filter = unsafe { content.as_ref() }.and_then(|content| filter(content, display));
        let Some((filter, config)) = filter else {
            let _ = tx.send(Err(failed(error)));
            return;
        };
        let (tx, target) = (tx.clone(), target.clone());
        let on_image = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
            // SAFETY: come sopra, un'immagine valida oppure null.
            let _ = tx.send(match unsafe { image.as_ref() } {
                Some(image) => write_png(image, &target),
                None => Err(failed(error)),
            });
        });
        // SAFETY: filtro e configurazione sono completi; il blocco viene copiato da chi lo riceve.
        unsafe { SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(&filter, &config, Some(&on_image)) };
    });
    // SAFETY: il blocco viene copiato da chi lo riceve e non tocca dati di questo thread.
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&on_content) };
    rx.recv_timeout(TIMEOUT).unwrap_or_else(|_| Err(failed(std::ptr::null_mut())))
}

/// Cosa catturare: il monitor richiesto (o il primo) senza le finestre di Granello.
fn filter(content: &SCShareableContent, display: u32) -> Option<(Retained<SCContentFilter>, Retained<SCStreamConfiguration>)> {
    let own = std::process::id() as i32;
    // SAFETY: solo letture di proprietà e costruttori; i metodi esistono da macOS 14, già verificato.
    unsafe {
        let displays = content.displays();
        let screen = displays.iter().find(|d| d.displayID() == display).or_else(|| displays.firstObject())?;
        let granello: Vec<_> = content.applications().iter().filter(|a| a.processID() == own).map(|a| a.retain()).collect();
        let alloc: Allocated<SCContentFilter> = SCContentFilter::alloc();
        let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            alloc,
            &screen,
            &NSArray::from_retained_slice(&granello),
            &NSArray::new(),
        );
        let (width, height) = pixels(filter.contentRect().size, f64::from(filter.pointPixelScale()));
        let config = SCStreamConfiguration::new();
        config.setWidth(width);
        config.setHeight(height);
        config.setShowsCursor(false);
        Some((filter, config))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(pid: i32, layer: i32, x: f64, width: f64) -> Window {
        Window { pid, layer, alpha: 1.0, frame: CGRect { origin: CGPoint { x, y: 0.0 }, size: CGSize { width, height: 800.0 } } }
    }

    #[test]
    fn picks_the_window_used_before_granello() {
        let own = 7;
        // davanti Granello, poi una barra e una finestrella: la call è la prima finestra vera
        let list = [window(own, 0, 0.0, 1000.0), window(2, 25, 0.0, 1000.0), window(3, 0, 0.0, 90.0), window(4, 0, 2000.0, 1000.0)];
        assert_eq!(front_point(&list, own).map(|p| (p.x, p.y)), Some((2500.0, 400.0)));
        assert!(front_point(&list[..1], own).is_none());
    }

    #[test]
    fn a_huge_screen_is_scaled_down() {
        assert_eq!(pixels(CGSize { width: 1512.0, height: 982.0 }, 2.0), (3024, 1964));
        assert_eq!(pixels(CGSize { width: 3008.0, height: 1692.0 }, 2.0), (3840, 2160));
    }

    /// Prova a mano (serve il permesso Registrazione schermo):
    /// `cargo test --lib captures_this_screen -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn captures_this_screen() {
        let target = std::env::temp_dir().join(format!("granello-screen-{}.png", std::process::id()));
        let started = std::time::Instant::now();
        let result = capture(target_display(), &target);
        println!("{:?} in {:?}", result, started.elapsed());
        let bytes = std::fs::read(&target).map(|b| b.len()).unwrap_or(0);
        let _ = std::fs::remove_file(&target);
        println!("{bytes} byte");
        result.unwrap();
        assert!(bytes > 0);
    }
}
