// Collapsible panels (<details>) open when the URL names them, as the
// upload's redirect to #attachments does.

import { feature } from "./features.js";

feature("details[id]", (details) => {
  if (location.hash === `#${details.id}`) details.open = true;
});
