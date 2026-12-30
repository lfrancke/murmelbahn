import { splitMoved, storeMoved } from '$lib/moved';

// Runs before any page reads the browser's storage or the fragment.
const { moved, rest } = splitMoved(location.hash);
if (moved !== null) {
  storeMoved(moved, localStorage);
  history.replaceState(history.state, '', location.pathname + location.search + rest);
}
