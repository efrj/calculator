const SERIES_COLORS = ["#38BDF8", "#A78BFA", "#34D399", "#FB7185", "#FBBF24"];

export class GraphPlotter {
  constructor(canvas, coordsEl, onViewportChange) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.coordsEl = coordsEl;
    this.onViewportChange = onViewportChange;

    this.xMin = -10;
    this.xMax = 10;
    this.yMin = -6;
    this.yMax = 6;
    this.autoY = true;

    this.data = null;
    this.integralBounds = null;
    this.hoverPos = null;
    this.isDragging = false;
    this.dragStart = { x: 0, y: 0, xMin: 0, xMax: 0, yMin: 0, yMax: 0 };

    this._bindEvents();
  }

  setViewport(xMin, xMax, yMin = null, yMax = null) {
    this.xMin = xMin;
    this.xMax = xMax;
    if (yMin !== null && yMax !== null) {
      this.yMin = yMin;
      this.yMax = yMax;
      this.autoY = false;
    } else {
      this.autoY = true;
    }
  }

  resetViewport() {
    this.xMin = -10;
    this.xMax = 10;
    this.yMin = -6;
    this.yMax = 6;
    this.autoY = true;
    if (this.onViewportChange) {
      this.onViewportChange(this.xMin, this.xMax);
    }
  }

  setData(graphResponse, integralBounds = null) {
    this.data = graphResponse;
    this.integralBounds = integralBounds;
    if (this.autoY && graphResponse) {
      this.yMin = graphResponse.y_auto_min;
      this.yMax = graphResponse.y_auto_max;
    }
    this.render();
  }

  resize() {
    if (!this.canvas.parentElement) return;
    const rect = this.canvas.parentElement.getBoundingClientRect();
    if (rect.width < 10 || rect.height < 10) return;
    const dpr = window.devicePixelRatio || 1;
    this.canvas.width = Math.floor(rect.width * dpr);
    this.canvas.height = Math.floor(rect.height * dpr);
    this.canvas.style.width = `${rect.width}px`;
    this.canvas.style.height = `${rect.height}px`;
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    this.width = rect.width;
    this.height = rect.height;
    this.render();
  }

  worldToScreen(wx, wy) {
    const sx = ((wx - this.xMin) / (this.xMax - this.xMin)) * this.width;
    const sy = this.height - ((wy - this.yMin) / (this.yMax - this.yMin)) * this.height;
    return { x: sx, y: sy };
  }

  screenToWorld(sx, sy) {
    const wx = this.xMin + (sx / this.width) * (this.xMax - this.xMin);
    const wy = this.yMax - (sy / this.height) * (this.yMax - this.yMin);
    return { x: wx, y: wy };
  }

  _niceStep(span) {
    const rough = span / 8;
    const pow10 = Math.pow(10, Math.floor(Math.log10(Math.max(rough, 1e-12))));
    const norm = rough / pow10;
    if (norm < 1.5) return 1 * pow10;
    if (norm < 3.5) return 2 * pow10;
    if (norm < 7.5) return 5 * pow10;
    return 10 * pow10;
  }

  render() {
    if (!this.width || !this.height) return;
    const ctx = this.ctx;
    const styles = getComputedStyle(document.documentElement);
    const bg = styles.getPropertyValue("--surface-inset").trim() || "#0B1120";
    const gridColor = styles.getPropertyValue("--border-subtle").trim() || "rgba(148,163,184,0.14)";
    const axisColor = styles.getPropertyValue("--text-muted").trim() || "#64748B";
    const textColor = styles.getPropertyValue("--text-secondary").trim() || "#94A3B8";

    ctx.clearRect(0, 0, this.width, this.height);
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, this.width, this.height);

    // Draw grid lines
    const xStep = this._niceStep(this.xMax - this.xMin);
    const yStep = this._niceStep(this.yMax - this.yMin);

    ctx.lineWidth = 1;
    ctx.strokeStyle = gridColor;
    ctx.fillStyle = textColor;
    ctx.font = "11px system-ui, -apple-system, sans-serif";

    const firstX = Math.ceil(this.xMin / xStep) * xStep;
    for (let x = firstX; x <= this.xMax; x += xStep) {
      const { x: sx } = this.worldToScreen(x, 0);
      ctx.beginPath();
      ctx.moveTo(sx, 0);
      ctx.lineTo(sx, this.height);
      ctx.stroke();

      if (Math.abs(x) > xStep * 1e-4) {
        const yAxisScreen = Math.min(Math.max(this.worldToScreen(0, 0).y, 16), this.height - 8);
        ctx.fillText(this._fmtTick(x), sx + 4, yAxisScreen - 4);
      }
    }

    const firstY = Math.ceil(this.yMin / yStep) * yStep;
    for (let y = firstY; y <= this.yMax; y += yStep) {
      const { y: sy } = this.worldToScreen(0, y);
      ctx.beginPath();
      ctx.moveTo(0, sy);
      ctx.lineTo(this.width, sy);
      ctx.stroke();

      if (Math.abs(y) > yStep * 1e-4) {
        const xAxisScreen = Math.min(Math.max(this.worldToScreen(0, 0).x, 6), this.width - 46);
        ctx.fillText(this._fmtTick(y), xAxisScreen + 6, sy - 4);
      }
    }

    // Main Axes x=0 and y=0
    ctx.strokeStyle = axisColor;
    ctx.lineWidth = 1.6;
    const origin = this.worldToScreen(0, 0);
    if (origin.x >= 0 && origin.x <= this.width) {
      ctx.beginPath();
      ctx.moveTo(origin.x, 0);
      ctx.lineTo(origin.x, this.height);
      ctx.stroke();
    }
    if (origin.y >= 0 && origin.y <= this.height) {
      ctx.beginPath();
      ctx.moveTo(0, origin.y);
      ctx.lineTo(this.width, origin.y);
      ctx.stroke();
    }

    if (!this.data || !this.data.series) return;

    // Shaded Definite Integral for first curve if active
    if (this.integralBounds && this.data.series[0]) {
      const [ia, ib] = this.integralBounds;
      const lo = Math.min(ia, ib);
      const hi = Math.max(ia, ib);
      const pts = this.data.series[0].points.filter(
        (p) => p.y !== null && p.x >= lo && p.x <= hi
      );
      if (pts.length > 1) {
        ctx.save();
        ctx.fillStyle = "rgba(56, 189, 248, 0.22)";
        ctx.beginPath();
        const startScreen = this.worldToScreen(pts[0].x, 0);
        ctx.moveTo(startScreen.x, startScreen.y);
        for (const p of pts) {
          const sp = this.worldToScreen(p.x, p.y);
          ctx.lineTo(sp.x, sp.y);
        }
        const endScreen = this.worldToScreen(pts[pts.length - 1].x, 0);
        ctx.lineTo(endScreen.x, endScreen.y);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      }
    }

    // Plot curves
    this.data.series.forEach((serie, idx) => {
      const color = SERIES_COLORS[idx % SERIES_COLORS.length];
      this._drawCurve(serie.points, color, 2.4, false);

      if (serie.derivative_points) {
        this._drawCurve(serie.derivative_points, "#F59E0B", 1.7, true);
      }

      // Draw Special Points (roots, maxima, minima, y-intercept)
      if (serie.special_points) {
        for (const sp of serie.special_points) {
          const pt = this.worldToScreen(sp.x, sp.y);
          if (pt.x < -10 || pt.x > this.width + 10 || pt.y < -10 || pt.y > this.height + 10) {
            continue;
          }
          ctx.beginPath();
          ctx.arc(pt.x, pt.y, 4.5, 0, Math.PI * 2);
          ctx.fillStyle = sp.kind === "root" ? "#34D399" : sp.kind === "y_intercept" ? "#38BDF8" : "#FBBF24";
          ctx.fill();
          ctx.lineWidth = 1.5;
          ctx.strokeStyle = bg;
          ctx.stroke();
        }
      }
    });

    // Crosshair cursor
    if (this.hoverPos) {
      ctx.save();
      ctx.setLineDash([4, 4]);
      ctx.strokeStyle = "rgba(148, 163, 184, 0.45)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(this.hoverPos.sx, 0);
      ctx.lineTo(this.hoverPos.sx, this.height);
      ctx.moveTo(0, this.hoverPos.sy);
      ctx.lineTo(this.width, this.hoverPos.sy);
      ctx.stroke();
      ctx.restore();
    }
  }

  _drawCurve(points, color, width, dashed) {
    const ctx = this.ctx;
    ctx.save();
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    if (dashed) ctx.setLineDash([6, 5]);
    ctx.beginPath();
    let penDown = false;
    for (const p of points) {
      if (p.y === null || p.y === undefined || !Number.isFinite(p.y)) {
        penDown = false;
        continue;
      }
      const sp = this.worldToScreen(p.x, p.y);
      if (sp.y < -this.height * 2 || sp.y > this.height * 3) {
        penDown = false;
        continue;
      }
      if (!penDown) {
        ctx.moveTo(sp.x, sp.y);
        penDown = true;
      } else {
        ctx.lineTo(sp.x, sp.y);
      }
    }
    ctx.stroke();
    ctx.restore();
  }

  _fmtTick(v) {
    if (Math.abs(v) < 1e-10) return "0";
    if (Math.abs(v) >= 1e5 || Math.abs(v) < 1e-3) return v.toExponential(1);
    return Number(v.toFixed(4)).toString();
  }

  _bindEvents() {
    this.canvas.addEventListener("mousedown", (e) => {
      this.isDragging = true;
      this.autoY = false;
      this.dragStart = {
        x: e.offsetX,
        y: e.offsetY,
        xMin: this.xMin,
        xMax: this.xMax,
        yMin: this.yMin,
        yMax: this.yMax,
      };
    });

    window.addEventListener("mouseup", () => {
      if (this.isDragging) {
        this.isDragging = false;
        if (this.onViewportChange) {
          this.onViewportChange(this.xMin, this.xMax);
        }
      }
    });

    this.canvas.addEventListener("mousemove", (e) => {
      const world = this.screenToWorld(e.offsetX, e.offsetY);
      this.hoverPos = { sx: e.offsetX, sy: e.offsetY, wx: world.x, wy: world.y };
      if (this.coordsEl) {
        this.coordsEl.textContent = `x: ${world.x.toFixed(4)}   y: ${world.y.toFixed(4)}`;
      }

      if (this.isDragging) {
        const dx = ((e.offsetX - this.dragStart.x) / this.width) * (this.dragStart.xMax - this.dragStart.xMin);
        const dy = ((e.offsetY - this.dragStart.y) / this.height) * (this.dragStart.yMax - this.dragStart.yMin);
        this.xMin = this.dragStart.xMin - dx;
        this.xMax = this.dragStart.xMax - dx;
        this.yMin = this.dragStart.yMin + dy;
        this.yMax = this.dragStart.yMax + dy;
      }
      this.render();
    });

    this.canvas.addEventListener("mouseleave", () => {
      this.hoverPos = null;
      this.render();
    });

    this.canvas.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        this.autoY = false;
        const factor = e.deltaY > 0 ? 1.15 : 1 / 1.15;
        const focus = this.screenToWorld(e.offsetX, e.offsetY);
        this.xMin = focus.x - (focus.x - this.xMin) * factor;
        this.xMax = focus.x + (this.xMax - focus.x) * factor;
        this.yMin = focus.y - (focus.y - this.yMin) * factor;
        this.yMax = focus.y + (this.yMax - focus.y) * factor;
        this.render();
        if (this.onViewportChange) {
          clearTimeout(this._wheelTimer);
          this._wheelTimer = setTimeout(() => {
            this.onViewportChange(this.xMin, this.xMax);
          }, 120);
        }
      },
      { passive: false }
    );
  }
}
