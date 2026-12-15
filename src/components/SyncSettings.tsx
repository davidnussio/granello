import { useCallback, useEffect, useState } from "react";
import { api, errorText } from "../api";
import { dayLabel, time } from "../format";
import { t } from "../i18n";
import type { SyncEvent, SyncPeer, SyncStatus } from "../types";

interface Props {
  /** Il vault aperto: cambiando vault cambia anche il sync che si mostra. */
  vaultId: string;
  toast: (text: string) => void;
}

/**
 * Impostazioni → Vault: il sync del vault aperto attraverso una cartella. Fase 0, anteprima per
 * sviluppatori (Impostazioni → Dati e privacy): la cartella contiene note e trascrizioni in chiaro.
 */
export default function SyncSettings({ vaultId, toast }: Props) {
  const [status, setStatus] = useState<SyncStatus | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => {
    api
      .syncStatus()
      .then(setStatus)
      .catch(() => setStatus(null));
  }, []);

  useEffect(() => {
    refresh();
    // il sync gira da solo ogni pochi secondi: lo stato si aggiorna di conseguenza
    const iv = setInterval(refresh, 5000);
    return () => clearInterval(iv);
  }, [refresh, vaultId]);

  const run = async (action: () => Promise<SyncStatus | null>) => {
    if (busy) return;
    setBusy(true);
    try {
      const next = await action();
      if (next) setStatus(next);
    } catch (e) {
      toast(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  if (!status?.available) return null;

  const choose = () =>
    run(async () => {
      const dir = await api.pickSyncDir();
      return dir ? api.enableSync(dir) : null;
    });

  return (
    <section className="card">
      <h3>{t("Sync tra i tuoi Mac")}</h3>
      <p className="warn small">
        {t(
          "Anteprima per sviluppatori: la cartella di sync contiene note e trascrizioni in chiaro. Provala solo con i dati di esempio.",
        )}
      </p>
      {status.blocked ? (
        <p className="muted small">{status.blocked}</p>
      ) : status.dir ? (
        <>
          <div className="vault-path muted small" title={status.dir}>
            {status.dir}
          </div>
          <p className="small">
            {[
              status.lastSync
                ? t("Cartella controllata: {when}", {
                    when: `${dayLabel(status.lastSync)} ${time(status.lastSync)}`,
                  })
                : t("Non ancora sincronizzato"),
              t("Dispositivi: {n}", { n: status.devices }),
              status.pending > 0 ? t("Modifiche da inviare: {n}", { n: status.pending }) : "",
              status.conflicts > 0 ? t("Versioni di note tenute da parte: {n}", { n: status.conflicts }) : "",
            ]
              .filter(Boolean)
              .join(" · ")}
          </p>
          {status.error && <p className="warn small">{status.error}</p>}
          {status.peers.length > 0 && <Peers peers={status.peers} />}
          <div className="row gap">
            <button className="btn small" disabled={busy} onClick={() => run(api.syncNow)}>
              {busy ? t("Sincronizzo…") : t("Sincronizza ora")}
            </button>
            <button
              className="btn small ghost"
              disabled={busy}
              onClick={() => run(api.syncReread)}
              title={t(
                "Rilegge da capo i log degli altri Mac: arriva anche quello che una versione precedente aveva saltato. Quello che c'è già non cambia.",
              )}
            >
              {t("Rileggi i log")}
            </button>
            <div className="spacer" />
            <button className="btn small ghost" disabled={busy} onClick={() => run(api.disableSync)}>
              {t("Smetti di sincronizzare")}
            </button>
          </div>
          {status.journal.length > 0 && <Journal events={status.journal} />}
        </>
      ) : (
        <>
          <p className="muted small">
            {t(
              "Sincronizza il vault aperto con gli altri tuoi Mac attraverso una cartella, per esempio in iCloud Drive. Scegli una cartella vuota, oppure quella in cui un altro Mac sincronizza già questo vault.",
            )}
          </p>
          <button className="btn small" disabled={busy} onClick={choose}>
            {t("Scegli la cartella di sync…")}
          </button>
        </>
      )}
      <SyncHelp />
    </section>
  );
}

const when = (at: number) => `${dayLabel(at)} ${time(at)}`;

/**
 * Ogni Mac che scrive nella cartella: quando ha scritto l'ultima volta e se c'è un suo file che
 * non arriva. «Cartella controllata» dice solo che questo Mac ha guardato: è qui che si vede se
 * l'altro ha mandato qualcosa.
 */
function Peers({ peers }: { peers: SyncPeer[] }) {
  return (
    <ul className="sync-peers small">
      {peers.map((p) => (
        <li key={p.device}>
          <span className="sync-peer-name">
            {p.me ? t("Questo Mac") : t("Altro Mac ({id})", { id: p.device })}
          </span>
          <span className="muted">
            {[
              p.lastWrite
                ? t("ultima scrittura: {when}", { when: when(p.lastWrite) })
                : t("non ha ancora scritto"),
              !p.me && p.read < p.files
                ? t("letti {read} file su {files}", { read: p.read, files: p.files })
                : "",
            ]
              .filter(Boolean)
              .join(" · ")}
          </span>
          {p.waiting && (
            <span className="warn sync-peer-wait">
              {t(
                "Il file {n} non arriva da {when} ({why}). Controlla che iCloud Drive abbia finito di caricare sull'altro Mac e di scaricare su questo.",
                { n: p.waiting.seq, when: when(p.waiting.since), why: p.waiting.why },
              )}
            </span>
          )}
        </li>
      ))}
    </ul>
  );
}

/** Cosa è una riga nel registro: nota, persona, gruppo… */
const entityLabel = (e: SyncEvent) =>
  ({
    meeting: t("Nota"),
    segment: t("Trascrizione"),
    person: t("Persona"),
    group: t("Gruppo"),
    project: t("Progetto"),
    chat: t("Chat"),
    file: t("Allegato"),
  })[e.entity] ?? e.entity;

/** Un campo, in parole. */
const fieldLabel = (f: string) =>
  ({
    title: t("titolo"),
    notes_md: t("note"),
    enhanced_md: t("note AI"),
    attendees: t("partecipanti"),
    group_ids: t("gruppi"),
    tags: t("tag"),
    privacy: t("privacy"),
    project_id: t("progetto"),
    pinned_at: t("fissata"),
    members: t("membri"),
    role: t("ruolo"),
    aliases: t("altri nomi"),
    email: t("email"),
    emails: t("mailing list"),
    name: t("nome"),
    content: t("testo"),
    text: t("testo"),
  })[f] ?? f;

/** Com'è andata, in parole. */
const outcomeLabel = (e: SyncEvent) =>
  ({
    new: e.kind === "sent" ? t("nuova") : t("arrivata"),
    changed: t("cambiata"),
    applied: t("applicata"),
    conflict: t("versione tenuta da parte"),
    deleted: t("cancellata"),
    already: t("c'era già"),
    older: t("più vecchia di quella qui"),
    missing: t("qui non c'è"),
    unknown: t("tipo sconosciuto: aggiorna Granello"),
    ok: e.kind === "file-sent" ? t("inviato") : t("ricevuto"),
    error: t("errore"),
    removed: t("tolta da questo Mac"),
    private: t("blindata qui: non cambia"),
    clock: t("ignorata: l'orologio dell'altro Mac è avanti"),
  })[e.outcome] ?? e.outcome;

/**
 * Il registro del sync: le ultime operazioni, inviate e ricevute, e com'è andata ciascuna. Per
 * capire perché una modifica non arriva (un Mac che non legge, una versione vecchia).
 */
function Journal({ events }: { events: SyncEvent[] }) {
  return (
    <details className="sync-journal small">
      <summary>{t("Ultime operazioni ({n})", { n: events.length })}</summary>
      <ol>
        {events.map((e, i) => (
          <li
            key={i}
            className={
              "sync-event " +
              e.kind +
              (["error", "unknown", "missing", "clock"].includes(e.outcome) ? " bad" : "")
            }
          >
            <span className="sync-when muted" title={`${dayLabel(e.at)} ${time(e.at)}`}>
              {time(e.at)}
            </span>
            <span
              className="sync-dir"
              title={
                e.kind === "orphan"
                  ? t("Tolta")
                  : e.kind === "sent" || e.kind === "file-sent"
                    ? t("Inviata")
                    : t("Ricevuta")
              }
            >
              {e.kind === "error"
                ? "!"
                : e.kind === "orphan"
                  ? "×"
                  : e.kind === "sent" || e.kind === "file-sent"
                    ? "↑"
                    : "↓"}
            </span>
            <span className="sync-what">
              {e.kind !== "error" && <span className="muted">{entityLabel(e)} </span>}
              <span className="sync-label">
                {e.entity === "chat" && e.label === "global" ? t("Chiedi alle note") : e.label}
              </span>
              {e.fields.length > 0 && <span className="muted"> · {e.fields.map(fieldLabel).join(", ")}</span>}
              {e.device && <span className="muted"> · {e.device}</span>}
            </span>
            {e.kind !== "error" && <span className="sync-outcome">{outcomeLabel(e)}</span>}
          </li>
        ))}
      </ol>
    </details>
  );
}

/** Come funziona il sync: cosa va nella cartella, cosa viaggia, come si aggiunge un altro Mac. */
function SyncHelp() {
  return (
    <details className="sync-help small">
      <summary>{t("Come funziona")}</summary>
      <p>
        {t(
          "Si sincronizza solo il vault aperto, non tutti. La cartella non è un vault: il vault resta dov'è, e nella cartella ogni Mac scrive le sue modifiche, che gli altri leggono e applicano. Per ogni campo vince la modifica più recente; se la stessa nota cambia su due Mac insieme, la versione rimasta indietro viene tenuta da parte.",
        )}
      </p>
      <p>
        {t(
          "Le modifiche partono quando smetti di scrivere per mezzo minuto, al più tardi dopo due minuti, e quando chiudi Granello; «Sincronizza ora» le manda subito. Poi è il servizio della cartella (iCloud Drive) a portarle all'altro Mac, con i suoi tempi.",
        )}
      </p>
      <ul>
        <li>
          <strong>{t("Viaggiano:")}</strong>{" "}
          {t(
            "note con il loro testo, note AI, partecipanti, gruppi e tag, trascrizioni, immagini e file allegati alle note, le chat, progetti, persone e gruppi.",
          )}
        </li>
        <li>
          <strong>{t("Non viaggiano:")}</strong>{" "}
          {t("audio e registrazioni, impostazioni, template, calendari, API key e la rubrica del Mac.")}
        </li>
        <li>
          <strong>{t("Mai:")}</strong>{" "}
          {t(
            "le note blindate, i loro allegati e le chat che le hanno lette. Un vault con privacy minima blindata non si sincronizza.",
          )}
        </li>
      </ul>
      <p>
        <strong>{t("Su un altro Mac")}</strong>
      </p>
      <ol>
        <li>{t("Accendi Impostazioni → Dati e privacy → Anteprime per sviluppatori.")}</li>
        <li>{t("Apri il vault che deve ricevere i dati, per esempio il Principale.")}</li>
        <li>{t("Qui, scegli la stessa cartella di sync.")}</li>
      </ol>
      <p>
        {t(
          "Il vault di quel Mac si unisce a questo: riceve le sue note e manda le proprie. Per tenerli separati, sull'altro Mac usa un vault nuovo e vuoto.",
        )}
      </p>
      <p>
        {t(
          "Ogni cartella appartiene a un solo vault. Per sincronizzare un altro vault, aprilo e scegli un'altra cartella vuota, per esempio Granello-Clienti accanto a questa.",
        )}
      </p>
    </details>
  );
}
