window.SwMouseSvg = {
  renderTop({ ledColor = "#00ff00", activeSlot = null, interactive = false, compact = false, lobby = false } = {}) {
    if (compact) {
      return `<img class="mouse-svg-compact" src="assets/m3-top.png" alt="Smailwolf M3 Pro" draggable="false"/>`;
    }
    if (lobby) {
      return `<img class="lobby-mouse-img" src="assets/m3-top.png" alt="Smailwolf M3 Pro" draggable="false"/>`;
    }

    const hot = (slot, cx, cy) =>
      interactive
        ? `<g class="mouse-hotspot ${activeSlot === slot ? "is-active" : ""}" data-slot="${slot}">
             <circle class="hotspot-ring" cx="${cx}" cy="${cy}" r="20"/>
             <circle class="hotspot-dot" cx="${cx}" cy="${cy}" r="7"/>
           </g>`
        : "";

    const isLedOff = !ledColor || String(ledColor).toLowerCase() === "#000000";

    return `
      <div class="mouse-photo-wrap">
        <img class="mouse-photo-img" src="assets/m3-top.png" alt="Smailwolf M3 Pro" draggable="false"/>
        <svg class="mouse-photo-overlay" viewBox="0 0 280 532" xmlns="http://www.w3.org/2000/svg">
          <defs>
            <filter id="swTopLedBlur" x="-120%" y="-120%" width="340%" height="340%">
              <feGaussianBlur stdDeviation="4"/>
            </filter>
          </defs>
          ${
            isLedOff
              ? ""
              : `<!-- Subtle live DPI LED halo around front wheel/DPI accent -->
          <rect x="131" y="178" width="16" height="34" rx="8" fill="none" stroke="${ledColor}" stroke-width="2.4" opacity="0.7" filter="url(#swTopLedBlur)"/>
          <circle cx="139" cy="195" r="3" fill="${ledColor}" opacity="0.82"/>`
          }

          ${hot(0, 82, 118)}
          ${hot(2, 139, 108)}
          ${hot(1, 196, 118)}
          ${hot(4, 17, 206)}
          ${hot(3, 17, 288)}
          ${hot(5, 139, 195)}
        </svg>
      </div>
    `;
  },

  renderBottom({ ledColor = "#00ff00" } = {}) {
    const isLedOff = !ledColor || String(ledColor).toLowerCase() === "#000000";
    return `
      <div class="mouse-photo-wrap mouse-photo-bottom">
        <img class="mouse-photo-img" src="assets/m3-bottom.png" alt="Smailwolf M3 Pro Bottom" draggable="false"/>
        <svg class="mouse-photo-overlay" viewBox="0 0 220 409" xmlns="http://www.w3.org/2000/svg">
          <defs>
            <radialGradient id="swDpiGlow" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stop-color="${ledColor}" stop-opacity="1"/>
              <stop offset="35%" stop-color="${ledColor}" stop-opacity="0.72"/>
              <stop offset="70%" stop-color="${ledColor}" stop-opacity="0.22"/>
              <stop offset="100%" stop-color="${ledColor}" stop-opacity="0"/>
            </radialGradient>
          </defs>
          ${
            isLedOff
              ? `<circle cx="49.5" cy="158" r="3" fill="rgba(255,255,255,0.12)" stroke="rgba(255,255,255,0.35)" stroke-width="0.8"/>`
              : `<!-- Live DPI indicator LED over underside M3 LED dot aperture -->
          <circle cx="49.5" cy="158" r="12" fill="url(#swDpiGlow)"/>
          <circle cx="49.5" cy="158" r="3.2" fill="${ledColor}" opacity="0.96"/>
          <circle cx="49.5" cy="158" r="1.4" fill="#ffffff" opacity="0.92"/>`
          }
        </svg>
      </div>
    `;
  },
};
