import { t } from "../i18n";
import { thisDevice } from "../platformText";

interface Props {
  enabled: boolean;
  onChange: (enabled: boolean) => void;
  /** Il percorso del programma di Granello: è lui, con `mcp`, il server che l'assistente avvia. */
  exe: string;
  toast: (t: string) => void;
}

/** Il percorso come va scritto in un terminale: tra apici se ha spazi o altri caratteri. */
const shell = (path: string) => (/^[\w./-]+$/.test(path) ? path : `'${path.replaceAll("'", "'\\''")}'`);

/**
 * L'accesso alle note per gli assistenti AI che parlano MCP (Claude, Cursor…): spento finché
 * l'utente non lo accende, poi mostra come collegarli.
 */
export default function McpSettings({ enabled, onChange, exe, toast }: Props) {
  const copy = async (text: string) => {
    await navigator.clipboard.writeText(text).catch(() => {});
    toast(t("Copiato negli appunti"));
  };
  const command = `claude mcp add granello -- ${shell(exe)} mcp`;
  const config = `{
  "mcpServers": {
    "granello": { "command": ${JSON.stringify(exe)}, "args": ["mcp"] }
  }
}`;
  const snippet = (label: string, text: string) => (
    <div className="snippet">
      <pre className="mono small" aria-label={label}>
        {text}
      </pre>
      <button className="btn small" onClick={() => void copy(text)}>
        {t("Copia")}
      </button>
    </div>
  );

  return (
    <section className="card">
      <h3>{t("Assistenti AI (MCP)")}</h3>
      <p className="muted small">
        {t(
          "Collega Claude, Cursor o un altro assistente che parla MCP: può leggere le tue note, le note AI e le trascrizioni, ma non modificarle. Le note blindate e quelle con parti da verificare restano su {device} e non gli arrivano mai. Quello che l'assistente legge va al modello che usa lui, non a quello che hai scelto in Granello.",
          { device: thisDevice() },
        )}
      </p>
      <label className="row gap check">
        <input type="checkbox" checked={enabled} onChange={(e) => onChange(e.target.checked)} />
        <span>{t("Lascia leggere le note agli assistenti AI")}</span>
      </label>
      {enabled && (
        <>
          <p className="small snippet-label">{t("Claude Code: esegui questo comando nel terminale.")}</p>
          {snippet("Claude Code", command)}
          <p className="small snippet-label">
            {t("Claude Desktop, Cursor e altri: aggiungi questo al loro file di configurazione MCP.")}
          </p>
          {snippet("MCP", config)}
          <p className="muted small">
            {t(
              "Senza altre indicazioni l'assistente legge tutti i vault. Per uno solo, chiediglielo nella domanda, oppure aggiungi --vault e il nome del vault dopo mcp: quel collegamento leggerà solo quello. Funziona anche con Granello chiuso.",
            )}
          </p>
        </>
      )}
    </section>
  );
}
