window.SwMouseSvg = {
  renderTop({ ledColor = "#00ff00", activeSlot = null, interactive = false, compact = false, lobby = false } = {}) {
    const isLedOff = !ledColor || String(ledColor).toLowerCase() === "#000000";
    const glow = isLedOff ? "rgba(255,255,255,0.12)" : ledColor;

    const hot = (slot, cx, cy) =>
      interactive
        ? `<g class="mouse-hotspot ${activeSlot === slot ? "is-active" : ""}" data-slot="${slot}">
             <circle class="hotspot-ring" cx="${cx}" cy="${cy}" r="18"/>
             <circle class="hotspot-dot" cx="${cx}" cy="${cy}" r="6.5"/>
           </g>`
        : "";

    const svgBody = `
      <defs>
        <linearGradient id="swShellGrad" x1="20%" y1="0%" x2="80%" y2="100%">
          <stop offset="0%" stop-color="var(--mouse-shell-top, #2b2e3a)"/>
          <stop offset="100%" stop-color="var(--mouse-shell-bot, #14161e)"/>
        </linearGradient>
        <linearGradient id="swBtnGrad" x1="0%" y1="0%" x2="0%" y2="100%">
          <stop offset="0%" stop-color="var(--mouse-button-top, #343846)"/>
          <stop offset="100%" stop-color="var(--mouse-button-bot, #1e202a)"/>
        </linearGradient>
        <radialGradient id="swLedGlow" cx="50%" cy="50%" r="50%">
          <stop offset="0%" stop-color="${glow}" stop-opacity="0.9"/>
          <stop offset="60%" stop-color="${glow}" stop-opacity="0.32"/>
          <stop offset="100%" stop-color="${glow}" stop-opacity="0"/>
        </radialGradient>
      </defs>

      <!-- Side buttons (Left side: Forward & Back) -->
      <path d="M40 158 L30 164 L29 204 L39 208 Z" fill="#181a22" stroke="var(--mouse-shell-rim, rgba(255,255,255,0.22))" stroke-width="1.2"/>
      <path d="M39 216 L29 220 L31 262 L41 266 Z" fill="#181a22" stroke="var(--mouse-shell-rim, rgba(255,255,255,0.22))" stroke-width="1.2"/>

      <!-- Main sculpted mouse chassis -->
      <path d="M133 22 C82 22 48 54 44 114 C40 168 42 222 44 274 C46 332 42 384 56 422 C70 456 97 468 133 468 C169 468 196 456 210 422 C224 384 220 332 222 274 C224 222 226 168 222 114 C218 54 184 22 133 22 Z"
            fill="url(#swShellGrad)" stroke="var(--mouse-shell-rim, rgba(255,255,255,0.24))" stroke-width="1.8"/>

      <!-- Left & Right Click Paddles -->
      <path d="M130 24 C86 24 54 53 50 112 C48 142 48 166 50 192 C72 197 98 198 124 196 L124 134 C118 128 118 76 124 68 L128 24 Z"
            fill="url(#swBtnGrad)" stroke="rgba(255,255,255,0.14)" stroke-width="1.2"/>
      <path d="M136 24 C180 24 212 53 216 112 C218 142 218 166 216 192 C194 197 168 198 142 196 L142 134 C148 128 148 76 142 68 L138 24 Z"
            fill="url(#swBtnGrad)" stroke="rgba(255,255,255,0.14)" stroke-width="1.2"/>

      <!-- Center Spine Recess -->
      <rect x="119" y="54" width="28" height="142" rx="14" fill="#101218" stroke="rgba(255,255,255,0.14)" stroke-width="1"/>

      <!-- Scroll Wheel -->
      <rect x="123.5" y="70" width="19" height="58" rx="8" fill="#1d202b" stroke="rgba(255,255,255,0.34)" stroke-width="1.2"/>
      <line x1="126" y1="81" x2="140" y2="81" stroke="rgba(255,255,255,0.22)" stroke-width="1.4"/>
      <line x1="126" y1="90" x2="140" y2="90" stroke="rgba(255,255,255,0.22)" stroke-width="1.4"/>
      <line x1="126" y1="99" x2="140" y2="99" stroke="rgba(255,255,255,0.22)" stroke-width="1.4"/>
      <line x1="126" y1="108" x2="140" y2="108" stroke="rgba(255,255,255,0.22)" stroke-width="1.4"/>
      <line x1="126" y1="117" x2="140" y2="117" stroke="rgba(255,255,255,0.22)" stroke-width="1.4"/>

      <!-- DPI Button -->
      <rect x="126.5" y="152" width="13" height="28" rx="6" fill="#232634" stroke="rgba(255,255,255,0.32)" stroke-width="1.1"/>
      <circle cx="133" cy="166" r="2.6" fill="${isLedOff ? "rgba(255,255,255,0.25)" : glow}"/>

      <!-- Live Palm LED Glow & Wolf Crest Accent -->
      ${
        isLedOff
          ? ""
          : `<ellipse cx="133" cy="368" rx="46" ry="38" fill="url(#swLedGlow)"/>
             <path d="M121 356 L127 346 L133 353 L139 346 L145 356 L139 374 L133 381 L127 374 Z" fill="${glow}" opacity="0.88"/>
             <path d="M84 446 Q133 464 182 446" fill="none" stroke="${glow}" stroke-width="3.2" stroke-linecap="round" opacity="0.82"/>`
      }
    `;

    if (compact) {
      return `<svg class="mouse-svg-compact" viewBox="0 0 266 488" xmlns="http://www.w3.org/2000/svg">${svgBody}</svg>`;
    }

    if (lobby) {
      return `<svg class="lobby-mouse-svg" viewBox="0 0 266 488" xmlns="http://www.w3.org/2000/svg">${svgBody}</svg>`;
    }

    return `
      <div class="mouse-photo-wrap">
        <svg class="mouse-photo-img" viewBox="0 0 266 488" xmlns="http://www.w3.org/2000/svg">
          ${svgBody}
          ${hot(0, 78, 118)}
          ${hot(2, 133, 99)}
          ${hot(1, 188, 118)}
          ${hot(4, 34, 184)}
          ${hot(3, 35, 240)}
          ${hot(5, 133, 166)}
        </svg>
      </div>
    `;
  },

  renderBottom({ ledColor = "#00ff00" } = {}) {
    const isLedOff = !ledColor || String(ledColor).toLowerCase() === "#000000";
    const glow = isLedOff ? "#334155" : ledColor;
    return `
      <div class="mouse-photo-wrap mouse-photo-bottom">
        <svg class="mouse-photo-img" viewBox="0 0 220 400" xmlns="http://www.w3.org/2000/svg">
          <defs>
            <radialGradient id="swDpiGlow" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stop-color="${glow}" stop-opacity="1"/>
              <stop offset="35%" stop-color="${glow}" stop-opacity="0.68"/>
              <stop offset="72%" stop-color="${glow}" stop-opacity="0.20"/>
              <stop offset="100%" stop-color="${glow}" stop-opacity="0"/>
            </radialGradient>
          </defs>
          <!-- Bottom baseplate -->
          <path d="M110 18 C68 18 40 45 37 96 C34 142 36 184 37 226 C39 272 36 318 48 348 C60 375 82 384 110 384 C138 384 160 375 172 348 C184 318 181 272 183 226 C184 184 186 142 183 96 C180 45 152 18 110 18 Z"
                fill="#151720" stroke="rgba(255,255,255,0.22)" stroke-width="1.8"/>

          <!-- PTFE skates -->
          <path d="M58 58 Q110 34 162 58 Q154 84 110 80 Q66 84 58 58 Z" fill="rgba(236,240,248,0.16)" stroke="rgba(255,255,255,0.22)" stroke-width="1"/>
          <path d="M62 332 Q110 356 158 332 Q152 362 110 366 Q68 362 62 332 Z" fill="rgba(236,240,248,0.16)" stroke="rgba(255,255,255,0.22)" stroke-width="1"/>

          <!-- PAW3311 Sensor housing -->
          <rect x="89" y="168" width="42" height="58" rx="9" fill="#0d0f15" stroke="rgba(255,255,255,0.24)" stroke-width="1.2"/>
          <circle cx="110" cy="197" r="9" fill="#090a0e" stroke="rgba(255,255,255,0.34)" stroke-width="1.2"/>
          <circle cx="110" cy="197" r="3" fill="#60a5fa" opacity="0.5"/>

          <!-- Tri-mode toggle -->
          <rect x="64" y="182" width="14" height="32" rx="4" fill="#0d0f15" stroke="rgba(255,255,255,0.22)" stroke-width="1"/>
          <rect x="66.5" y="185" width="9" height="10" rx="2" fill="#94a3b8"/>

          <!-- Live DPI Stage LED aperture -->
          ${
            isLedOff
              ? `<circle cx="148" cy="197" r="5" fill="rgba(255,255,255,0.12)" stroke="rgba(255,255,255,0.35)" stroke-width="1"/>`
              : `<circle cx="148" cy="197" r="18" fill="url(#swDpiGlow)"/>
                 <circle cx="148" cy="197" r="5.5" fill="${glow}" opacity="0.96"/>
                 <circle cx="148" cy="197" r="2.2" fill="#ffffff" opacity="0.92"/>`
          }
        </svg>
      </div>
    `;
  },
};
