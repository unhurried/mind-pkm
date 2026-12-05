## Decisions

Record each successful asset rename with the editor's text snapshot. Resolve the recorded paths relative to the page's assets folder and use the same validation as the original rename. Move the file before applying a history step so a failed move leaves the step available to retry.

Check the find bar's input focus before handling Tab. Keep page and table navigation available when focus is in the document.
