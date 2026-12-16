// Lo schermo da catturare con la schermata, quando ce n'è più di uno. La scelta vale per questo
// Mac e resta tra un avvio e l'altro; se quello schermo non è collegato, Granello sceglie da sé.
const KEY = "granello.screenshot.display";

/** Lo schermo scelto a mano, oppure null: lo sceglie Granello. */
export const shotDisplay = () => localStorage.getItem(KEY);

export function setShotDisplay(key: string | null) {
  if (key) localStorage.setItem(KEY, key);
  else localStorage.removeItem(KEY);
}
