(() => {
  if (window.__discordiaBackdropPress) return;
  window.__discordiaBackdropPress = true;
  let pressed = null;
  addEventListener('mousedown', e => { pressed = e.target; }, true);
  // A click goes to the nearest common ancestor of press and release, so choosing a <select>
  // option drawn past the dialog, or a drag ending outside it, "clicked" the backdrop and closed it.
  addEventListener('click', e => {
    const target = e.target;
    if (target?.classList?.contains('dxf-backdrop-in') && pressed !== target) e.stopPropagation();
  }, true);
})();
