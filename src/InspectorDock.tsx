import { useRef, type ReactNode } from "react";

const MIN_HEIGHT = 25;
const MAX_HEIGHT = 55;
const KEYBOARD_STEP = 5;

function measureDock(dock: HTMLDivElement | null) {
  const workspace = dock?.parentElement;
  if (!dock || !workspace) return null;
  const { paddingTop, paddingBottom } = getComputedStyle(workspace);
  const area =
    workspace.clientHeight - parseFloat(paddingTop) - parseFloat(paddingBottom);
  return area > 0
    ? { area, height: (dock.getBoundingClientRect().height / area) * 100 }
    : null;
}

export function InspectorDock({
  height,
  onResize,
  children,
}: {
  height: number;
  onResize: (height: number) => void;
  children: ReactNode;
}) {
  const dock = useRef<HTMLDivElement>(null);
  const drag = useRef<{ y: number; height: number; area: number } | null>(null);
  function resize(value: number) {
    onResize(Math.min(MAX_HEIGHT, Math.max(MIN_HEIGHT, value)));
  }
  return (
    <div className="inspector-dock" ref={dock} style={{ height: `${height}%` }}>
      <div
        className="inspector-divider"
        role="separator"
        tabIndex={0}
        aria-label="Resize event inspector"
        aria-orientation="horizontal"
        aria-controls="event-inspector"
        aria-valuemin={MIN_HEIGHT}
        aria-valuemax={MAX_HEIGHT}
        aria-valuenow={Math.round(height)}
        aria-valuetext={`Preferred height: ${Math.round(height)} percent of workspace`}
        onPointerDown={(event) => {
          if (event.button !== 0 || !event.isPrimary) return;
          const size = measureDock(dock.current);
          if (!size) return;
          drag.current = { y: event.clientY, ...size };
          event.currentTarget.focus({ preventScroll: true });
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={(event) => {
          if (
            !drag.current ||
            !event.currentTarget.hasPointerCapture(event.pointerId)
          )
            return;
          const { y, height, area } = drag.current;
          resize(height + ((y - event.clientY) / area) * 100);
        }}
        onLostPointerCapture={() => {
          drag.current = null;
        }}
        onKeyDown={(event) => {
          switch (event.key) {
            case "ArrowUp":
            case "ArrowDown":
              resize(
                Math.round(measureDock(dock.current)?.height ?? height) +
                  (event.key === "ArrowUp" ? KEYBOARD_STEP : -KEYBOARD_STEP),
              );
              break;
            case "Home":
              resize(MIN_HEIGHT);
              break;
            case "End":
              resize(MAX_HEIGHT);
              break;
            default:
              return;
          }
          event.preventDefault();
        }}
      />
      {children}
    </div>
  );
}
