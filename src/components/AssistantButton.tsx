import { useEffect, useRef } from "react";
import { t } from "../i18n";
import { Sparkles } from "../sparkles";

export default function AssistantButton({
  open,
  busy,
  onToggle,
}: {
  open: boolean;
  busy: boolean;
  onToggle: () => void;
}) {
  const button = useRef<HTMLButtonElement>(null);
  const dust = useRef<HTMLSpanElement>(null);

  useEffect(() => {
    const el = button.current;
    if (!el) return;
    let last = 0;
    const glow = (amount: number) => {
      if (amount === last) return;
      el.style.setProperty("--ai-near", String(amount));
      last = amount;
    };
    const move = (event: PointerEvent) => {
      if (event.pointerType !== "mouse") return glow(0);
      const rect = el.getBoundingClientRect();
      const distance = Math.hypot(
        event.clientX - rect.left - rect.width / 2,
        event.clientY - rect.top - rect.height / 2,
      );
      // Sale gradualmente negli ultimi 44 px prima del bordo del pulsante.
      glow(Math.min(1, Math.max(0, (60 - distance) / 44)));
    };
    const reset = () => glow(0);
    document.addEventListener("pointermove", move, { passive: true });
    document.documentElement.addEventListener("pointerleave", reset);
    window.addEventListener("blur", reset);
    return () => {
      document.removeEventListener("pointermove", move);
      document.documentElement.removeEventListener("pointerleave", reset);
      window.removeEventListener("blur", reset);
    };
  }, []);

  const activate = () => {
    const particles = dust.current;
    if (particles && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      for (const running of particles.getAnimations()) running.cancel();
      particles.animate(
        [
          { transform: "scale(.6)", opacity: 0 },
          { opacity: 0.52, offset: 0.2 },
          { transform: "scale(1.35)", opacity: 0 },
        ],
        { duration: 460, easing: "ease-out" },
      );
    }
    onToggle();
  };
  return (
    <button
      ref={button}
      type="button"
      className={"ai-toggle" + (open ? " on" : "") + (busy ? " busy" : "")}
      onClick={activate}
      aria-pressed={open}
      aria-label={open ? t("Chiudi l'assistente AI") : t("Apri l'assistente AI")}
      title={
        busy
          ? t("L'AI sta scrivendo…")
          : open
            ? t("Chiudi l'assistente AI (⌘J per tornare al campo)")
            : t("Assistente AI: scrive nelle note e risponde sulla nota (⌘J)")
      }
    >
      <Sparkles />
      <span ref={dust} aria-hidden="true" className="ai-toggle-dust" />
    </button>
  );
}
