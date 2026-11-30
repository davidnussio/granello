import { t } from "../i18n";

/** Le parole che la trascrizione deve scrivere proprio così: una per riga. */
export default function VocabularySettings({
  terms,
  onChange,
}: {
  terms: string[];
  onChange: (terms: string[]) => void;
}) {
  const saved = terms.join("\n");
  return (
    <section className="card">
      <h3>{t("Vocabolario")}</h3>
      <label className="field">
        <span>{t("Parole da scrivere così")}</span>
        <textarea
          // dopo il salvataggio torna la lista ripulita (spazi, doppioni): il campo la mostra
          key={saved}
          rows={6}
          defaultValue={saved}
          placeholder={t("NordLine\nNordLine Studio\nOKR")}
          spellCheck={false}
          onBlur={(e) => {
            const next = e.target.value
              .split("\n")
              .map((w) => w.trim())
              .filter(Boolean);
            if (next.join("\n") !== saved) onChange(next);
          }}
        />
        <small className="muted">
          {t(
            "Nomi di prodotti, sigle e termini, uno per riga. La trascrizione li scrive così anche quando li sente spezzati o con le maiuscole sbagliate («nord line», «Nordline»). Le note AI li ricevono insieme ai partecipanti.",
          )}
        </small>
      </label>
    </section>
  );
}
