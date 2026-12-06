import { useRef, useState } from "react";
import { api, errorText } from "../api";
import ThemeGallery from "./ThemeGallery";
import { Sparkles } from "../sparkles";
import { t } from "../i18n";
import {
  colorKeys,
  currentColors,
  readableLabel,
  isColor,
  loadThemes,
  saveThemes,
  type ColorKey,
  type CustomTheme,
  type Themes,
} from "../theme";

const labels = (): Record<ColorKey, string> => ({
  bg: t("Sfondo"),
  panel: t("Barra laterale"),
  card: t("Schede"),
  line: t("Bordi"),
  text: t("Testo"),
  muted: t("Testo secondario"),
  accent: t("Accento"),
  "on-accent": t("Testo su accento"),
  "on-rec": t("Testo su registrazione"),
  "accent-soft": t("Sfondo accentato"),
  ai: t("Elementi AI"),
  rec: t("Registrazione"),
});

export default function ThemeSettings({ toast }: { toast: (message: string) => void }) {
  const [themes, setThemes] = useState(loadThemes);
  const [draft, setDraft] = useState<CustomTheme | null>(null);
  const [description, setDescription] = useState("");
  const [generating, setGenerating] = useState(false);
  const [generationError, setGenerationError] = useState("");
  const generation = useRef(0);

  function closeEditor() {
    generation.current++;
    setGenerating(false);
    setDescription("");
    setGenerationError("");
    setDraft(null);
  }

  async function generate() {
    if (!draft || generating || !description.trim()) return;
    const current = ++generation.current;
    setGenerating(true);
    setGenerationError("");
    try {
      const proposal = await api.draftTheme(description.trim(), draft.colors);
      if (generation.current === current) {
        setDraft(
          (latest) =>
            latest && {
              ...latest,
              name: latest.name.trim() ? latest.name : proposal.name,
              colors: {
                ...proposal.colors,
                "on-accent": readableLabel(proposal.colors.accent, proposal.colors["on-accent"]),
                "on-rec": readableLabel(proposal.colors.rec, proposal.colors["on-rec"]),
              },
            },
        );
      }
    } catch (e) {
      if (generation.current === current) setGenerationError(errorText(e));
    } finally {
      if (generation.current === current) setGenerating(false);
    }
  }

  const selected = themes.custom.find((th) => th.id === themes.selected);
  const names = labels();
  function save(next: Themes) {
    try {
      saveThemes(next);
      setThemes(next);
      closeEditor();
    } catch {
      toast(t("Salvataggio del tema non riuscito. Libera spazio e riprova."));
    }
  }
  function updateColor(k: ColorKey, value: string) {
    if (!draft) return;
    const colors = { ...draft.colors, [k]: value };
    if ((k === "accent" || k === "rec") && isColor(value)) {
      const label = k === "accent" ? "on-accent" : "on-rec";
      colors[label] = readableLabel(value, colors[label]);
    }
    setDraft({ ...draft, colors });
  }
  return (
    <section className="card">
      <ThemeGallery themes={themes} editing={!!draft} onSelect={(id) => save({ ...themes, selected: id })} />
      {!draft ? (
        <div className="row gap">
          <button
            className="btn"
            onClick={() => setDraft({ id: "user-" + crypto.randomUUID(), name: "", colors: currentColors() })}
          >
            {t("Crea tema")}
          </button>
          {selected && (
            <button className="btn" onClick={() => setDraft(selected)}>
              {t("Modifica tema")}
            </button>
          )}
        </div>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const theme = { ...draft, name: draft.name.trim() };
            if (generating || !theme.name || !colorKeys.every((k) => isColor(theme.colors[k]))) return;
            save({
              selected: theme.id,
              custom: themes.custom.some((th) => th.id === theme.id)
                ? themes.custom.map((th) => (th.id === theme.id ? theme : th))
                : [...themes.custom, theme],
            });
          }}
        >
          <label className="field">
            <span>{t("Nome del tema")}</span>
            <input
              required
              autoFocus
              maxLength={80}
              value={draft.name}
              onChange={(e) => setDraft({ ...draft, name: e.target.value })}
            />
          </label>
          <div className="field">
            <label htmlFor="theme-request">{t("Descrivi il tema all’AI")}</label>
            <textarea
              id="theme-request"
              rows={2}
              maxLength={2000}
              value={description}
              disabled={generating}
              placeholder={t("Es. Un tema scuro con sfondo blu notte e accenti rame")}
              onChange={(e) => setDescription(e.target.value)}
            />
            <small className="muted">
              {t("Il modello delle note riceve la descrizione e i colori attuali.")}
            </small>
            <div>
              <button
                className="btn"
                type="button"
                disabled={
                  generating || !description.trim() || !colorKeys.every((k) => isColor(draft.colors[k]))
                }
                onClick={generate}
              >
                <Sparkles /> {generating ? t("Generazione in corso…") : t("Genera palette")}
              </button>
            </div>
            {generationError && (
              <small role="alert" className="error">
                {generationError}
              </small>
            )}
          </div>
          <div className="theme-colors">
            {colorKeys.map((k) => (
              <div key={k}>
                <label htmlFor={"theme-" + k}>{names[k]}</label>
                <div className="theme-color">
                  <input
                    disabled={generating}
                    type="color"
                    aria-label={t("Scegli colore per {elemento}", { elemento: names[k] })}
                    value={isColor(draft.colors[k]) ? draft.colors[k] : "#000000"}
                    onChange={(e) => updateColor(k, e.target.value)}
                  />
                  <input
                    id={"theme-" + k}
                    disabled={generating}
                    required
                    pattern="#[0-9a-fA-F]{6}"
                    placeholder="#RRGGBB"
                    maxLength={7}
                    value={draft.colors[k]}
                    onChange={(e) => updateColor(k, e.target.value)}
                  />
                </div>
              </div>
            ))}
          </div>
          <div className="row gap">
            <button
              className="btn primary"
              disabled={generating || !draft.name.trim() || !colorKeys.every((k) => isColor(draft.colors[k]))}
            >
              {t("Salva e applica")}
            </button>
            <button type="button" className="btn" onClick={closeEditor}>
              {t("Annulla")}
            </button>
          </div>
        </form>
      )}
    </section>
  );
}
