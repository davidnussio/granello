import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";

/** Da dove arriva la voce: il microfono di questo Mac o l'audio della chiamata. */
export type Channel = "mic" | "call";

/** Quante persone hanno un bottone loro; le altre stanno nel menu. Sono anche le scorciatoie ⌘1…⌘6. */
const QUICK = 6;

const lower = (s: string) => s.toLowerCase();

/**
 * Chi sta parlando adesso, mentre si registra: un clic (o ⌘1…⌘6, ⌘0 per tornare a te o agli altri)
 * e da quel momento la trascrizione lo attribuisce a quella persona. Vale per il microfono quando
 * più persone parlano allo stesso Mac, per la chiamata quando dall'altra parte parlano in tanti.
 */
export default function SpeakerStrip({
  people,
  spoken,
  mic,
  call,
  callAvailable,
  callHeard,
  onChange,
}: {
  /** Tutti quelli tra cui scegliere, nell'ordine della nota. */
  people: string[];
  /** Chi ha già parlato nella trascrizione, nell'ordine in cui è comparso: viene per primo. */
  spoken: string[];
  /** Chi è indicato adesso al microfono ("me" = tu) e nella chiamata ("them" = gli altri). */
  mic: string;
  call: string;
  /** Si sta registrando anche l'audio della chiamata. */
  callAvailable: boolean;
  /** Dalla chiamata è già arrivato parlato: allora i nomi vanno lì, e il microfono resta tuo. */
  callHeard: boolean;
  onChange: (channel: Channel, name: string) => void;
}) {
  // la scelta di chi usa la riga vince su quella automatica (riunione in sala con qualcuno in chiamata)
  const [chosen, setChosen] = useState<Channel | null>(null);
  const channel: Channel = !callAvailable ? "mic" : (chosen ?? (callHeard ? "call" : "mic"));
  const current = channel === "mic" ? mic : call;
  const fallback = channel === "mic" ? "me" : "them";

  const known = new Set(people.map(lower));
  const first = spoken.filter((n) => known.has(lower(n)));
  const ordered = [...first, ...people.filter((p) => !first.some((n) => lower(n) === lower(p)))];
  const quick = ordered.slice(0, QUICK);
  const rest = ordered.slice(QUICK);

  // le scorciatoie leggono sempre l'ultima versione della riga
  const keys = useRef({ quick, fallback, channel, onChange });
  keys.current = { quick, fallback, channel, onChange };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey || !/^[0-9]$/.test(e.key)) return;
      const now = keys.current;
      const n = Number(e.key);
      const name = n === 0 ? now.fallback : now.quick[n - 1];
      if (!name) return;
      e.preventDefault();
      now.onChange(now.channel, name);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const chip = (name: string, label: string, key: string) => (
    <button
      key={name}
      className={"chip speaker-chip" + (lower(current) === lower(name) ? " on" : "")}
      aria-pressed={lower(current) === lower(name)}
      title={t("Da adesso parla {name} ({key})", { name: label, key })}
      onClick={() => onChange(channel, name)}
    >
      <span className="speaker-chip-name">{label}</span>
      <kbd>{key}</kbd>
    </button>
  );

  return (
    <div className="speaker-strip" role="group" aria-label={t("Chi sta parlando")}>
      {callAvailable ? (
        <button
          className="chip speaker-channel"
          onClick={() => setChosen(channel === "mic" ? "call" : "mic")}
          title={
            channel === "mic"
              ? t("I nomi vanno a chi parla al microfono di questo Mac. Clic per la chiamata.")
              : t("I nomi vanno a chi parla nella chiamata; al microfono resti tu. Clic per il microfono.")
          }
        >
          {channel === "mic" ? t("Al microfono:") : t("Nella chiamata:")}
        </button>
      ) : (
        <span className="muted small speaker-channel">{t("Al microfono:")}</span>
      )}
      {chip(fallback, channel === "mic" ? t("Io") : t("Altri"), "⌘0")}
      {quick.map((name, i) => chip(name, name, `⌘${i + 1}`))}
      {rest.length > 0 && (
        <select
          className={"chip select" + (rest.some((n) => lower(n) === lower(current)) ? " on" : "")}
          value={rest.find((n) => lower(n) === lower(current)) ?? ""}
          onChange={(e) => e.target.value && onChange(channel, e.target.value)}
          aria-label={t("Altre persone")}
        >
          <option value="">{t("Altre {n} persone…", { n: rest.length })}</option>
          {rest.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </select>
      )}
    </div>
  );
}
