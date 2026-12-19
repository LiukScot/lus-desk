/** Closes a dialog with a press outside it. A press that starts inside, as when
 * selecting the text of a field, does not close it wherever it ends. */
export function closeOutside(dialog: HTMLDialogElement) {
  let outside = false;
  const press = (event: Event) => (outside = event.target === dialog);
  const click = (event: Event) => event.target === dialog && outside && dialog.close();
  dialog.addEventListener('pointerdown', press);
  dialog.addEventListener('click', click);
  return () => {
    dialog.removeEventListener('pointerdown', press);
    dialog.removeEventListener('click', click);
  };
}
