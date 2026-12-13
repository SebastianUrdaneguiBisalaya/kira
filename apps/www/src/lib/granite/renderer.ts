import { fragmentShader, vertexShader } from "./shader";

/** The outline of the Kira mark in its 1024 × 1024 box. */
const MARK = [
  243, 173, 416, 173, 416, 360, 607, 173, 782, 173, 511, 446, 759, 704, 569, 704, 416, 548, 416,
  695, 243, 867,
];

const UNIFORMS = ["R", "F", "U", "L", "S", "Z", "C", "E", "G"] as const;

/** Where the mark sits on a canvas of a given CSS size. */
export type GraniteLayout = (
  width: number,
  height: number,
) => {
  x: number;
  y: number;
  scale: number;
  bevel: number;
  brightness: number;
  /** Highest device pixel ratio to draw at; lower is cheaper on a large canvas. */
  maxRatio?: number;
};

/**
 * Where the light starts, from 0 to 1 on each axis, until `setLight` moves it; or `"mark"` to keep
 * it fixed on the centre of the mark.
 */
export type GraniteLight = { x: number; y: number } | "mark";

/** What scrolling changes: how close the view is, how open the mark is and how centred. */
export type GraniteView = { zoom: number; cut: number; pan: number };

export type Granite = {
  setView(view: GraniteView): void;
  /** Moves the light towards a point of the viewport, unless it is fixed on the mark. */
  setLight(clientX: number, clientY: number): void;
  destroy(): void;
};

/** Asks the browser to give the context back after losing it. */
const onLost = (event: Event) => event.preventDefault();

/**
 * Draws the slab on `canvas`, only when something changes and only while it is near the screen.
 * Returns `null` without WebGL.
 */
export function createGranite(
  canvas: HTMLCanvasElement,
  layout: GraniteLayout,
  start: GraniteLight,
): Granite | null {
  // The last frame is kept: otherwise the browser may drop it off screen and show black on return.
  const gl = canvas.getContext("webgl", { antialias: false, preserveDrawingBuffer: true });
  if (!gl) return null;

  let uniforms: Record<(typeof UNIFORMS)[number], WebGLUniformLocation | null> | null = null;
  const view: GraniteView = { zoom: 1, cut: 0, pan: 0 };
  const light = start === "mark" ? null : { ...start, targetX: start.x, targetY: start.y };
  let width = 0;
  let height = 0;
  let ratio = 1;
  let frame = 0;
  let near = true;

  const compile = () => {
    const program = gl.createProgram();
    for (const [type, source] of [
      [gl.VERTEX_SHADER, vertexShader],
      [gl.FRAGMENT_SHADER, fragmentShader],
    ] as const) {
      const shader = gl.createShader(type);
      if (!shader) return;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return;
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const position = gl.getAttribLocation(program, "a");
    gl.enableVertexAttribArray(position);
    gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0);
    uniforms = Object.fromEntries(
      UNIFORMS.map((name) => [name, gl.getUniformLocation(program, name)]),
    ) as NonNullable<typeof uniforms>;
    gl.uniform2fv(gl.getUniformLocation(program, "V"), new Float32Array(MARK));
  };

  const draw = () => {
    frame = 0;
    if (!uniforms || !width || !height) return;
    const mark = layout(width, height);
    const towards = (from: number, to: number) => from + (to - from) * view.pan;
    const focusX = towards(mark.x, width / 2);
    const focusY = towards(mark.y, height / 2);
    if (light) {
      light.x += (light.targetX - light.x) * 0.11;
      light.y += (light.targetY - light.y) * 0.11;
    }
    const lightX = light ? light.x * width : focusX;
    const lightY = light ? light.y * height : focusY;
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.uniform2f(uniforms.R, width * ratio, height * ratio);
    gl.uniform2f(uniforms.F, focusX * ratio, focusY * ratio);
    gl.uniform2f(uniforms.U, towards(512, 388), towards(520, 452));
    gl.uniform2f(uniforms.L, lightX * ratio, lightY * ratio);
    gl.uniform1f(uniforms.S, mark.scale * ratio);
    gl.uniform1f(uniforms.Z, view.zoom);
    gl.uniform1f(uniforms.C, view.cut);
    gl.uniform1f(uniforms.E, mark.bevel * ratio);
    gl.uniform1f(uniforms.G, mark.brightness);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    // Lets the page show the canvas only once there is something on it.
    canvas.dataset.painted = "";
    if (light && Math.abs(light.targetX - light.x) + Math.abs(light.targetY - light.y) > 0.002) {
      request();
    }
  };
  // A slab far from the screen is not redrawn as the pointer moves.
  const request = () => {
    if (near) frame ||= requestAnimationFrame(draw);
  };

  const resize = new ResizeObserver(() => {
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    ratio = Math.min(window.devicePixelRatio || 1, layout(width, height).maxRatio ?? 1.5);
    canvas.width = width * ratio;
    canvas.height = height * ratio;
    // Resizing clears the canvas, so it is redrawn in the same frame.
    draw();
  });
  // Coming near the screen repaints, a screen ahead, so it is ready on arrival.
  const visibility = new IntersectionObserver(
    ([entry]) => {
      near = entry?.isIntersecting ?? true;
      request();
    },
    { rootMargin: "100%" },
  );
  const onRestored = () => {
    compile();
    request();
  };

  compile();
  resize.observe(canvas);
  visibility.observe(canvas);
  // A layout may follow the text, which moves once its font arrives.
  void document.fonts.ready.then(request);
  canvas.addEventListener("webglcontextlost", onLost);
  canvas.addEventListener("webglcontextrestored", onRestored);

  return {
    setView(next) {
      Object.assign(view, next);
      request();
    },
    setLight(clientX, clientY) {
      if (!light) return;
      const box = canvas.getBoundingClientRect();
      const x = (clientX - box.left) / box.width;
      const y = (clientY - box.top) / box.height;
      // A pointer elsewhere on the page would leave the light off the slab, and the slab black.
      if (x < 0 || x > 1 || y < 0 || y > 1) return;
      light.targetX = x;
      light.targetY = y;
      request();
    },
    destroy() {
      cancelAnimationFrame(frame);
      resize.disconnect();
      visibility.disconnect();
      canvas.removeEventListener("webglcontextlost", onLost);
      canvas.removeEventListener("webglcontextrestored", onRestored);
    },
  };
}
