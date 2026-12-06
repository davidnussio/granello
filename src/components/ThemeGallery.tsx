import { useState, useSyncExternalStore, type CSSProperties } from "react";
import { t } from "../i18n";
import { editorThemes, type Colors, type Themes } from "../theme";

const systemScheme = window.matchMedia("(prefers-color-scheme: dark)");
function listenScheme(update: () => void) {
  systemScheme.addEventListener("change", update);
  return () => systemScheme.removeEventListener("change", update);
}
const systemIsDark = () => systemScheme.matches;
const searchable = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

interface Choice {
  id: string;
  name: string;
  colors?: Colors;
}

function Miniature({ choice, dark }: { choice: Choice; dark: boolean }) {
  const base = choice.id === "system" ? (dark ? "dark" : "light") : choice.id;
  const style =
    choice.colors &&
    (Object.fromEntries(Object.entries(choice.colors).map(([k, v]) => ["--" + k, v])) as
      | CSSProperties
      | undefined);
  return (
    <span
      aria-hidden="true"
      className="theme-mini"
      data-base={choice.colors ? undefined : base}
      style={style}
    >
      <span className="theme-mini-side">
        <i />
        <i />
        <i />
      </span>
      <span className="theme-mini-page">
        <b>Aa</b>
        <i />
        <i />
        <em />
      </span>
    </span>
  );
}

export default function ThemeGallery({
  themes,
  editing,
  onSelect,
}: {
  themes: Themes;
  editing: boolean;
  onSelect: (id: string) => void;
}) {
  const [query, setQuery] = useState("");
  const dark = useSyncExternalStore(listenScheme, systemIsDark);
  const choices: Choice[] = [
    { id: "system", name: t("Come il sistema") },
    { id: "light", name: t("Chiaro") },
    { id: "dark", name: t("Scuro") },
    { id: "ink", name: t("Inchiostro") },
    ...editorThemes,
    ...themes.custom,
  ];
  const active = choices.find((th) => th.id === themes.selected)!;
  const filter = searchable(query.trim());
  const visible = choices.filter((th) => searchable(th.name).includes(filter));
  return (
    <div className="theme-gallery">
      <div className="theme-gallery-heading">
        <span>{t("Tema attivo")}</span>
        <strong>{active.name}</strong>
      </div>
      {!editing && (
        <>
          <input
            className="search"
            type="search"
            aria-label={t("Cerca un tema")}
            placeholder={t("Cerca un tema")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {visible.length ? (
            <div className="theme-grid" role="radiogroup" aria-label={t("Tema attivo")}>
              {visible.map((choice) => (
                <label key={choice.id} className="theme-choice">
                  <input
                    type="radio"
                    name="appearance-theme"
                    checked={choice.id === themes.selected}
                    onChange={() => onSelect(choice.id)}
                  />
                  <Miniature choice={choice} dark={dark} />
                  <span className="theme-choice-name">
                    {choice.name}
                    {choice.id === themes.selected && <span aria-hidden="true">✓</span>}
                  </span>
                </label>
              ))}
            </div>
          ) : (
            <p role="status" className="muted">
              {t("Nessun tema trovato")}
            </p>
          )}
        </>
      )}
    </div>
  );
}
