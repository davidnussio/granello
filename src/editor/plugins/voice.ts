import type { Editor } from "@tiptap/react";
import { t } from "../../i18n";
import type { EditorPlugin } from "../types";

/** Chiede alla pagina della nota di cominciare (o finire) la dettatura in questo editor. */
export const DICTATE_EVENT = "granello:dictate";

export const voice: EditorPlugin = {
  name: "voice",
  commands: [
    {
      id: "dictate",
      get title() {
        return t("Detta nella nota");
      },
      get hint() {
        return t("Scrivi parlando: il testo entra mentre parli (⇧⌘D)");
      },
      icon: "🎙",
      get group() {
        return t("Note");
      },
      keywords: [
        "detta",
        "dettatura",
        "voce",
        "microfono",
        "parla",
        "dictate",
        "dictation",
        "voice",
        "mic",
        "speech",
      ],
      run: (e) => {
        e.commands.focus();
        window.dispatchEvent(new CustomEvent<Editor>(DICTATE_EVENT, { detail: e }));
      },
    },
  ],
};
