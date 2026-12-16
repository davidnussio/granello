import { useCallback, useEffect, useState } from "react";
import { api, errorText } from "../api";
import { t } from "../i18n";
import type { CloudStatus, Settings } from "../types";

interface Props {
  s: Settings;
  save: (patch: Partial<Settings>) => Promise<boolean>;
  toast: (t: string) => void;
  /** In attesa che l'utente confermi nel browser (vedi `useCloudConnect`). */
  waiting: boolean;
  /** Cambia a ogni collegamento riuscito: lo stato va riletto. */
  version: number;
  connect: () => void;
}

/** Collega Granello Cloud dal browser e rilegge le impostazioni, che il backend ha aggiornato. */
export function useCloudConnect(reload: () => Promise<Settings>, toast: (t: string) => void) {
  const [waiting, setWaiting] = useState(false);
  const [version, setVersion] = useState(0);
  // chiuse le Impostazioni non resta niente in ascolto
  useEffect(() => () => void api.cloudConnectCancel().catch(() => {}), []);

  const connect = async () => {
    setWaiting(true);
    try {
      const status = await api.cloudConnect();
      const s = await reload();
      setVersion((v) => v + 1);
      const all = [s.notesModel, s.chatModel].every((m) => m.providerId === status.providerId);
      toast(
        all
          ? t("Granello Cloud è collegato: note AI e chat sono pronte")
          : t("Granello Cloud è collegato. I modelli che usavi sono rimasti gli stessi"),
      );
    } catch (e) {
      toast(errorText(e));
    } finally {
      setWaiting(false);
    }
  };
  return { waiting, version, connect };
}

/** Granello Cloud tra i provider: niente indirizzo né chiave, solo l'account collegato. */
export default function CloudProvider({ s, save, toast, waiting, version, connect }: Props) {
  const [status, setStatus] = useState<CloudStatus | null>(null);
  const [failed, setFailed] = useState(false);

  const refresh = useCallback(() => {
    setFailed(false);
    api
      .cloudStatus()
      .then(setStatus)
      .catch(() => setFailed(true));
  }, []);
  useEffect(refresh, [refresh, version]);

  const disconnect = async () => {
    try {
      const revoked = await api.cloudDisconnect();
      toast(
        revoked
          ? t("Granello Cloud è scollegato")
          : t(
              "Scollegato da questo computer. Il servizio non ha risposto: revoca la chiave anche su ai.dambox.ch",
            ),
      );
      refresh();
    } catch (e) {
      toast(errorText(e));
    }
  };

  const connected = status?.connected ? status : null;
  const defaults = connected?.defaults;
  const uses = (providerId: string) => providerId === connected?.providerId;

  let text: string;
  if (waiting) text = t("Conferma nel browser che si è aperto: Granello aspetta la risposta.");
  else if (failed) text = t("Granello Cloud non risponde: controlla la connessione.");
  else if (!status) text = t("Controllo il collegamento…");
  else if (connected)
    text = t("Collegato come {email}. Restano {n} crediti.", {
      email: connected.email,
      n: connected.credits,
    });
  else
    text = t("Non è collegato. Premi Collega ed entra dal browser: modelli e chiave si impostano da soli.");

  return (
    <>
      <p className="cloud-status" role="status">
        {text}
      </p>
      <div className="row gap cloud-actions">
        {waiting ? (
          <button className="btn small" onClick={() => void api.cloudConnectCancel()}>
            {t("Annulla")}
          </button>
        ) : failed ? (
          <button className="btn small" onClick={refresh}>
            {t("Riprova")}
          </button>
        ) : connected ? (
          <>
            {defaults && !(uses(s.notesModel.providerId) && uses(s.chatModel.providerId)) && (
              <button
                className="btn small primary"
                onClick={() =>
                  void save({
                    notesModel: { providerId: connected.providerId, model: defaults.notes },
                    chatModel: { providerId: connected.providerId, model: defaults.chat },
                  })
                }
              >
                {t("Usa per note AI e chat")}
              </button>
            )}
            <button className="btn small" onClick={() => void disconnect()}>
              {t("Scollega")}
            </button>
          </>
        ) : (
          status && (
            <button className="btn small primary" onClick={connect}>
              {t("Collega")}
            </button>
          )
        )}
      </div>
      <small className="muted">
        {t(
          "Il servizio di dambox per Granello, per ora su invito: note e trascrizioni vengono inviate a ai.dambox.ch.",
        )}
      </small>
    </>
  );
}
