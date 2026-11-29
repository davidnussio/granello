import { useCallback, useEffect, useState } from "react";
import { api } from "./api";

/** I tipi di proposta che si possono scartare. */
export type DismissalKind = "dupe" | "group" | "hint";

/**
 * Le proposte scartate di un tipo: «non sono la stessa persona», un gruppo suggerito, «aggiungi X
 * al team». Stanno nel vault (e il sync le porta sugli altri Mac); quelle che le versioni di prima
 * tenevano nella memoria del browser (`legacyKey`) ci passano una volta sola.
 */
export function useDismissed(
  kind: DismissalKind,
  legacyKey: string,
): [ReadonlySet<string>, (keys: string[]) => void] {
  const [keys, setKeys] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    let live = true;
    void (async () => {
      let legacy: string[] = [];
      try {
        const raw: unknown = JSON.parse(localStorage.getItem(legacyKey) ?? "[]");
        legacy = Array.isArray(raw) ? raw.filter((x): x is string => typeof x === "string") : [];
      } catch {
        // niente memoria del browser: niente da portare
      }
      if (legacy.length) {
        try {
          await api.dismiss(kind, legacy);
          localStorage.removeItem(legacyKey);
        } catch {
          // ci si riprova la prossima volta
        }
      }
      const stored = await api.listDismissals(kind).catch(() => legacy);
      if (live) setKeys(new Set([...stored, ...legacy]));
    })();
    return () => {
      live = false;
    };
  }, [kind, legacyKey]);
  const add = useCallback(
    (more: string[]) => {
      setKeys((now) => new Set([...now, ...more]));
      void api.dismiss(kind, more).catch(() => {});
    },
    [kind],
  );
  return [keys, add];
}
