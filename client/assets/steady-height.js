// A dialog marked data-dxf-steady slides to its content's height instead of jumping: taller at
// once when a fold opens, shorter a moment after content goes, so a list emptying while it is
// typed into does not make the dialog bob.
(() => {
  if (window.__dxfSteadyHeight) return;
  window.__dxfSteadyHeight = true;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const SLIDE = 'height .18s cubic-bezier(.2, 0, 0, 1)';
  const SHRINK_AFTER = 160;

  const steady = el => {
    if (el.__dxfSteady) return;
    el.__dxfSteady = stop;
    let held = 0;
    let queued = null;
    let sliding = 0;
    let shrinking = 0;

    // offsetHeight, not the client rect: the opening animation draws a dialog scaled down.
    const natural = () => {
      el.style.transition = 'none';
      el.style.height = 'auto';
      const h = el.offsetHeight;
      el.style.height = held ? held + 'px' : '';
      void el.offsetHeight;
      return h;
    };
    const slide = (from, to) => {
      held = to;
      if (!from || reduce.matches) {
        el.style.height = to + 'px';
        return;
      }
      el.style.height = from + 'px';
      void el.offsetHeight;
      el.style.transition = SLIDE;
      el.style.height = to + 'px';
      clearTimeout(sliding);
      sliding = setTimeout(() => { sliding = 0; queue(); }, 220);
    };
    const settle = () => {
      queued = null;
      if (!el.isConnected) return stop();
      // Measuring mid-slide would cut it short; the slide's end looks again.
      if (sliding) return;
      const want = natural();
      if (want > held + 0.5) {
        clearTimeout(shrinking);
        shrinking = 0;
        return slide(held, want);
      }
      if (want < held - 0.5) {
        if (!shrinking) shrinking = setTimeout(() => {
          shrinking = 0;
          if (!el.isConnected || sliding) return queue();
          const now = natural();
          if (now < held - 0.5) slide(held, now);
        }, SHRINK_AFTER);
      } else {
        clearTimeout(shrinking);
        shrinking = 0;
      }
      if (held && el.style.height !== held + 'px') el.style.height = held + 'px';
    };
    function queue() {
      if (queued !== null) return;
      queued = requestAnimationFrame(settle);
    }
    const ours = r => r.target === el && r.attributeName === 'style' && (!held || el.style.height === held + 'px');
    const watch = new MutationObserver(records => { if (!records.every(ours)) queue(); });
    function stop() {
      watch.disconnect();
      if (queued !== null) cancelAnimationFrame(queued);
      el.removeEventListener('toggle', queue, true);
      el.removeEventListener('load', queue, true);
      removeEventListener('resize', queue);
      clearTimeout(sliding);
      clearTimeout(shrinking);
      delete el.__dxfSteady;
    }
    watch.observe(el, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['open', 'class', 'hidden', 'style'] });
    el.addEventListener('toggle', queue, true);
    el.addEventListener('load', queue, true);
    addEventListener('resize', queue);
    settle();
  };

  const scan = node => {
    if (node.nodeType !== 1) return;
    if (node.matches('[data-dxf-steady]')) steady(node);
    node.querySelectorAll('[data-dxf-steady]').forEach(steady);
  };
  const start = () => {
    new MutationObserver(records => records.forEach(r => {
      r.removedNodes.forEach(node => {
        if (node.nodeType !== 1 || node.isConnected) return;
        node.__dxfSteady?.();
        node.querySelectorAll('[data-dxf-steady]').forEach(el => el.__dxfSteady?.());
      });
      r.addedNodes.forEach(node => { if (node.isConnected) scan(node); });
    }))
      .observe(document, { childList: true, subtree: true });
    scan(document.body);
  };
  if (document.body) start();
  else addEventListener('DOMContentLoaded', start, { once: true });
})();
