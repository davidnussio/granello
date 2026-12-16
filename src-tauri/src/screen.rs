//! Lo schermo intero in un'immagine, per il pulsante della schermata. Si usa ScreenCaptureKit
//! (macOS 14 e successivi), che lascia Granello fuori dall'immagine senza nasconderlo: in call
//! la finestra non sparisce e il cursore resta dov'era. Su macOS 13 resta `screencapture`.

use anyhow::Result;
use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{AnyThread, MainThreadMarker, Message};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSScreen};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize, CFUUID};
use objc2_core_graphics::{
    CGDisplayBounds, CGError, CGGetActiveDisplayList, CGImage, CGMainDisplayID, CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSString};
use objc2_screen_capture_kit::{SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration};
use std::path::Path;
use std::ptr::NonNull;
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

/// Quanta parte del suo schermo deve occupare Granello perché la call stia probabilmente su un
/// altro: sul portatile la finestra com'è all'inizio basta già.
const COVERS: f64 = 0.5;

fn center(r: &CGRect) -> CGPoint {
    CGPoint { x: r.origin.x + r.size.width / 2.0, y: r.origin.y + r.size.height / 2.0 }
}

/// Lo schermo su cui sta il centro di una finestra.
fn display_of(frame: &CGRect, displays: &[(u32, CGRect)]) -> Option<u32> {
    let c = center(frame);
    let inside = |r: &CGRect| c.x >= r.origin.x && c.x < r.origin.x + r.size.width && c.y >= r.origin.y && c.y < r.origin.y + r.size.height;
    displays.iter().find(|(_, r)| inside(r)).map(|(id, _)| *id)
}

/// Lo schermo da catturare, senza una scelta fatta a mano. Le finestre vanno dalla più vicina a
/// chi guarda: di norma vale quella usata prima di Granello. Se però Granello occupa gran parte
/// del suo schermo, la call che si sta guardando è su un altro: lì vale la finestra più vicina
/// tra quelle degli altri schermi. Barre, pannelli e finestrelle non contano.
fn choose(displays: &[(u32, CGRect)], windows: &[Window], own: i32) -> Option<u32> {
    let real = |w: &&Window| w.layer == 0 && w.alpha > 0.0 && w.frame.size.width >= 200.0 && w.frame.size.height >= 150.0;
    let others: Vec<u32> = windows.iter().filter(real).filter(|w| w.pid != own).filter_map(|w| display_of(&w.frame, displays)).collect();
    let covered = windows.iter().filter(real).find(|w| w.pid == own).and_then(|w| {
        let id = display_of(&w.frame, displays)?;
        let (_, screen) = displays.iter().find(|(d, _)| *d == id)?;
        let part = (w.frame.size.width * w.frame.size.height) / (screen.size.width * screen.size.height);
        (part >= COVERS).then_some(id)
    });
    others.iter().find(|id| Some(**id) != covered).or_else(|| others.first()).copied()
}

/// Gli schermi collegati, il principale per primo.
fn displays() -> Vec<(u32, CGRect)> {
    let (mut ids, mut count) = ([0u32; 16], 0u32);
    // SAFETY: c'è posto per tutti gli schermi dichiarati e i puntatori sono validi.
    let found = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if found != CGError::Success {
        return Vec::new();
    }
    ids[..count as usize].iter().map(|id| (*id, CGDisplayBounds(*id))).collect()
}

#[link(name = "ColorSync", kind = "framework")]
extern "C-unwind" {
    fn CGDisplayCreateUUIDFromDisplayID(display: u32) -> Option<NonNull<CFUUID>>;
}

/// Un nome fisso dello schermo: il numero di CoreGraphics può cambiare riavviando o staccando
/// il cavo, questo no.
fn key(display: u32) -> Option<String> {
    // SAFETY: la funzione segue la regola «Create»: l'oggetto restituito è nostro.
    let uuid = unsafe { CFRetained::from_raw(CGDisplayCreateUUIDFromDisplayID(display)?) };
    CFUUID::new_string(None, Some(&uuid)).map(|s| s.to_string())
}

/// Uno schermo da proporre nel menu della schermata.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    pub key: String,
    /// Come lo chiama macOS («Schermo integrato», il modello del monitor). Vuoto se non si sa.
    pub name: String,
}

/// Gli schermi collegati. I nomi si leggono solo dal thread principale.
pub fn list() -> Vec<Display> {
    let names: Vec<(u32, String)> = MainThreadMarker::new()
        .map(|mtm| {
            let number = NSString::from_str("NSScreenNumber");
            let id = |s: &NSScreen| s.deviceDescription().objectForKey(&number)?.downcast::<NSNumber>().ok().map(|n| n.as_u32());
            NSScreen::screens(mtm).iter().filter_map(|s| Some((id(&s)?, s.localizedName().to_string()))).collect()
        })
        .unwrap_or_default();
    displays()
        .into_iter()
        .filter_map(|(id, _)| {
            let name = names.iter().find(|(n, _)| *n == id).map(|(_, name)| name.clone()).unwrap_or_default();
            Some(Display { key: key(id)?, name })
        })
        .collect()
}

/// Lo schermo da catturare: quello scelto a mano se è collegato, altrimenti il più probabile.
pub fn target_display(chosen: Option<&str>) -> u32 {
    let displays = displays();
    let picked = chosen.and_then(|c| displays.iter().find(|(id, _)| key(*id).as_deref() == Some(c)).map(|(id, _)| *id));
    picked.or_else(|| choose(&displays, &windows(), std::process::id() as i32)).unwrap_or_else(|| CGMainDisplayID())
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

    fn rect(x: f64, width: f64, height: f64) -> CGRect {
        CGRect { origin: CGPoint { x, y: 0.0 }, size: CGSize { width, height } }
    }

    fn window(pid: i32, layer: i32, x: f64, width: f64) -> Window {
        Window { pid, layer, alpha: 1.0, frame: rect(x, width, 800.0) }
    }

    const OWN: i32 = 7;

    #[test]
    fn picks_the_window_used_before_granello() {
        let screens = [(1, rect(0.0, 2560.0, 1440.0)), (2, rect(2560.0, 1512.0, 982.0))];
        // davanti Granello, piccolo; poi una barra e una finestrella: la call è la prima vera
        let list = [window(OWN, 0, 0.0, 1000.0), window(2, 25, 0.0, 1000.0), window(3, 0, 0.0, 90.0), window(4, 0, 2700.0, 1000.0)];
        assert_eq!(choose(&screens, &list, OWN), Some(2));
        // call e Granello affiancati sullo stesso schermo
        let side = [window(OWN, 0, 0.0, 1000.0), window(4, 0, 1200.0, 1000.0), window(5, 0, 2700.0, 1000.0)];
        assert_eq!(choose(&screens, &side, OWN), Some(1));
        assert_eq!(choose(&screens, &list[..1], OWN), None);
    }

    #[test]
    fn looks_elsewhere_when_granello_fills_its_screen() {
        let screens = [(1, rect(0.0, 1512.0, 982.0)), (2, rect(1512.0, 2560.0, 1440.0)), (3, rect(4072.0, 1920.0, 1080.0))];
        // il browser dietro Granello è stato usato dopo la call, che però è quella che si vede
        let list = [window(OWN, 0, 100.0, 1180.0), window(3, 0, 100.0, 1200.0), window(4, 0, 4100.0, 1000.0), window(5, 0, 1600.0, 1000.0)];
        assert_eq!(choose(&screens, &list, OWN), Some(3));
        // niente sugli altri schermi: resta quello di Granello
        assert_eq!(choose(&screens, &list[..2], OWN), Some(1));
        // uno schermo solo
        assert_eq!(choose(&screens[..1], &list, OWN), Some(1));
    }

    #[test]
    fn a_huge_screen_is_scaled_down() {
        assert_eq!(pixels(CGSize { width: 1512.0, height: 982.0 }, 2.0), (3024, 1964));
        assert_eq!(pixels(CGSize { width: 3008.0, height: 1692.0 }, 2.0), (3840, 2160));
    }

    /// Prova a mano: ogni schermo collegato ha un nome fisso suo, e sceglierlo lo cattura.
    /// `cargo test --lib captures_each_display -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn captures_each_display() {
        let all = displays();
        let keys: Vec<String> = all.iter().map(|(id, _)| key(*id).unwrap()).collect();
        println!("{} schermi, automatico: {}", all.len(), target_display(None));
        for ((id, bounds), k) in all.iter().zip(&keys) {
            assert_eq!(keys.iter().filter(|other| *other == k).count(), 1);
            assert_eq!(target_display(Some(k)), *id);
            let target = std::env::temp_dir().join(format!("granello-screen-{}-{id}.png", std::process::id()));
            let result = capture(*id, &target);
            let png = std::fs::read(&target).unwrap_or_default();
            let _ = std::fs::remove_file(&target);
            result.unwrap();
            let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
            println!("schermo {id}: {}x{} punti, immagine {}x{}", bounds.size.width, bounds.size.height, side(16), side(20));
            let ratio = f64::from(side(16)) / f64::from(side(20));
            assert!((ratio - bounds.size.width / bounds.size.height).abs() < 0.01);
        }
        assert_eq!(target_display(Some("non-collegato")), target_display(None));
    }

    /// Prova a mano (serve il permesso Registrazione schermo):
    /// `cargo test --lib captures_this_screen -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn captures_this_screen() {
        let target = std::env::temp_dir().join(format!("granello-screen-{}.png", std::process::id()));
        let started = std::time::Instant::now();
        let result = capture(target_display(None), &target);
        println!("{:?} in {:?}", result, started.elapsed());
        let bytes = std::fs::read(&target).map(|b| b.len()).unwrap_or(0);
        let _ = std::fs::remove_file(&target);
        println!("{bytes} byte");
        result.unwrap();
        assert!(bytes > 0);
    }
}
