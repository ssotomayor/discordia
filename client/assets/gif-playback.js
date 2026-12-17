(() => {
  if (window.__dxfGifPlayback) return;
  window.__dxfGifPlayback = true;
  const images = new Map();
  // Fixed-height attachments can drop their resource without moving the scroll anchor.
  const empty = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
  let scrolling = false, resume;
  let focused = document.hasFocus();
  const isGiphy = src => /(?:^https?:\/\/)?(?:[a-zA-Z0-9-]+\.)*giphy\.com\//i.test(src) && /\.(?:gif|webp)(?:[?#]|$)/i.test(src);
  const isGif = src => /^data:image\/gif[;,]/i.test(src) || /\.gif(?:[?#]|$)/i.test(src) || isGiphy(src);
  const giphyPair = src => {
    if (!isGiphy(src)) return null;
    if (/_s\.gif(?=[?#]|$)/i.test(src)) {
      return { source: src.replace(/_s\.gif(?=[?#]|$)/i, '.gif'), poster: src };
    }
    return { source: src, poster: src.replace(/\.(?:gif|webp)(?=[?#]|$)/i, '_s.gif') };
  };

  const later = window.requestIdleCallback
    ? callback => window.requestIdleCallback(callback, { timeout: 500 })
    : callback => setTimeout(callback, 0);

  // Drawn when the page is idle and at the size shown: a full-size PNG encode per GIF,
  // inside the observer that sees a channel's rows arrive, held the switch's first paint.
  function makePoster(img, state) {
    if (state.poster || state.posterFailed || state.posterPending) return;
    state.posterPending = true;
    later(() => {
      state.posterPending = false;
      if (!img.isConnected || images.get(img) !== state || state.poster || state.posterFailed ||
          img.getAttribute('src') !== state.source || !img.complete || !img.naturalWidth || !img.naturalHeight) return;
      try {
        const shown = (img.clientWidth || img.naturalWidth) * (window.devicePixelRatio || 1);
        const scale = Math.min(1, Math.max(1, shown) / img.naturalWidth);
        const canvas = document.createElement('canvas');
        canvas.width = Math.max(1, Math.round(img.naturalWidth * scale));
        canvas.height = Math.max(1, Math.round(img.naturalHeight * scale));
        canvas.getContext('2d').drawImage(img, 0, 0, canvas.width, canvas.height);
        state.poster = canvas.toDataURL('image/png');
        canvas.width = canvas.height = 0;
      } catch {
        // Remote images without CORS cannot supply a readable poster frame.
        state.posterFailed = true;
      }
      update(img, state);
    });
  }

  function update(img, state) {
    const play = state.visible && focused && !document.hidden && !(state.chat && scrolling) &&
      (!img.hasAttribute('data-gif-hover') || state.hovered);
    if (state.managed && (!state.visible || document.hidden)) {
      if (img.getAttribute('src') !== empty) img.setAttribute('src', empty);
      return;
    }
    if (state.managed && !state.poster && img.getAttribute('src') !== state.source) {
      img.setAttribute('src', state.source);
    }
    if (!state.animated) return;
    if (!play && !state.poster && !state.posterFailed && img.getAttribute('src') === state.source &&
        img.complete && img.naturalWidth && img.naturalHeight) {
      makePoster(img, state);
    }
    const src = play ? state.source : state.poster;
    if (src && img.getAttribute('src') !== src) img.setAttribute('src', src);
  }

  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      const state = images.get(entry.target);
      if (!state) continue;
      state.visible = entry.isIntersecting && entry.intersectionRatio > 0;
      update(entry.target, state);
    }
  });

  function track(img) {
    const managed = img.getAttribute('data-chat-src');
    const src = managed || img.getAttribute('src') || '';
    const old = images.get(img);
    if (old && old.managed === managed && (src === old.source || src === old.poster)) {
      update(img, old);
      return;
    }
    if (old) untrack(img, old);
    const animated = isGif(src);
    if (src === empty || (!managed && !animated)) return;
    const giphy = giphyPair(src);
    const source = giphy ? giphy.source : src;
    const chat = !!managed || !!img.closest('#dxf-chat-scroll');
    const poster = giphy ? giphy.poster :
      chat && /^\/image-data\/[^/?]+\.gif$/i.test(src) ? src + '?still' : null;
    const hoverTarget = img.hasAttribute('data-gif-hover') ? img.closest('button') || img : img;
    const state = { source, poster, managed, animated, chat, visible: false, hovered: hoverTarget.matches(':hover'), hoverTarget };
    state.load = () => update(img, state);
    state.enter = () => { state.hovered = true; update(img, state); };
    state.leave = () => { state.hovered = false; update(img, state); };
    img.addEventListener('load', state.load);
    hoverTarget.addEventListener('mouseenter', state.enter);
    hoverTarget.addEventListener('mouseleave', state.leave);
    images.set(img, state);
    observer.observe(img);
    update(img, state);
  }

  function untrack(img, state) {
    observer.unobserve(img);
    img.removeEventListener('load', state.load);
    state.hoverTarget.removeEventListener('mouseenter', state.enter);
    state.hoverTarget.removeEventListener('mouseleave', state.leave);
    images.delete(img);
    if (state.managed && !img.isConnected) img.setAttribute('src', empty);
  }

  function scan(root) {
    if (root.matches?.('img')) track(root);
    root.querySelectorAll?.('img').forEach(track);
  }

  new MutationObserver(records => {
    for (const record of records) {
      if (record.type === 'attributes') track(record.target);
      else record.addedNodes.forEach(scan);
    }
    for (const [img, state] of images) if (!img.isConnected) untrack(img, state);
  }).observe(document.documentElement, {
    subtree: true, childList: true, attributes: true, attributeFilter: ['src', 'data-gif-hover', 'data-chat-src'],
  });
  function updateChat() {
    for (const [img, state] of images) {
      if (state.chat && state.animated && state.visible) update(img, state);
    }
  }
  document.addEventListener('scroll', event => {
    if (event.target.id !== 'dxf-chat-scroll') return;
    if (!scrolling) {
      scrolling = true;
      updateChat();
    }
    clearTimeout(resume);
    resume = setTimeout(() => {
      scrolling = false;
      updateChat();
    }, 300);
  }, { capture: true, passive: true });
  function refresh() {
    for (const [img, state] of images) {
      state.hovered = state.hoverTarget.matches(':hover');
      update(img, state);
    }
  }
  window.addEventListener('blur', () => { focused = false; refresh(); });
  window.addEventListener('focus', () => { focused = true; refresh(); });
  document.addEventListener('visibilitychange', refresh);
  scan(document);
})();
