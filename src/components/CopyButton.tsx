import type { ReactNode } from "react";
import type { CopyFormat } from "../copy";
import { t } from "../i18n";

interface Props {
  className: string;
  onCopy: (format: CopyFormat) => void;
  disabled?: boolean;
  /** Cosa si copia, se il bottone è solo un'icona. */
  label?: string;
  children: ReactNode;
}

/** Il bottone Copia: un clic va bene per ogni programma, ⌥ clic copia solo il Markdown. */
export default function CopyButton({ className, onCopy, disabled, label, children }: Props) {
  return (
    <button
      type="button"
      className={className}
      disabled={disabled}
      aria-label={label}
      title={`${label ?? t("Copia")} (${t("⌥ clic: solo Markdown")})`}
      onClick={(e) => onCopy(e.altKey ? "markdown" : "rich")}
    >
      {children}
    </button>
  );
}
