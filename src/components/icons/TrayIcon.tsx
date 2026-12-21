/** The tray icon, the same shapes as scripts/lanty/make_icons.py; uses currentColor like a macOS template image. */
type TrayIconState = "idle" | "recording" | "transcribing";

const PATHS: Record<TrayIconState, string> = {
  idle: "M11.75 24h0a3 3 0 0 1 3 3v10a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-10a3 3 0 0 1 3 -3zM21.75 14h0a3 3 0 0 1 3 3v30a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-30a3 3 0 0 1 3 -3zM31.75 21h0a3 3 0 0 1 3 3v16a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-16a3 3 0 0 1 3 -3zM43.75 9H54.75A2.5 2.5 0 0 1 54.75 14H51.75V50H54.75A2.5 2.5 0 0 1 54.75 55H43.75A2.5 2.5 0 0 1 43.75 50H46.75V14H43.75A2.5 2.5 0 0 1 43.75 9z",
  recording:
    "M15 1h34a14 14 0 0 1 14 14v34a14 14 0 0 1 -14 14h-34a14 14 0 0 1 -14 -14v-34a14 14 0 0 1 14 -14zM17.42 26.24h0a2.16 2.16 0 0 1 2.16 2.16v7.2a2.16 2.16 0 0 1 -2.16 2.16h-0a2.16 2.16 0 0 1 -2.16 -2.16v-7.2a2.16 2.16 0 0 1 2.16 -2.16zM24.62 19.04h0a2.16 2.16 0 0 1 2.16 2.16v21.6a2.16 2.16 0 0 1 -2.16 2.16h-0a2.16 2.16 0 0 1 -2.16 -2.16v-21.6a2.16 2.16 0 0 1 2.16 -2.16zM31.82 24.08h0a2.16 2.16 0 0 1 2.16 2.16v11.52a2.16 2.16 0 0 1 -2.16 2.16h-0a2.16 2.16 0 0 1 -2.16 -2.16v-11.52a2.16 2.16 0 0 1 2.16 -2.16zM40.46 15.44H48.38A1.8 1.8 0 0 1 48.38 19.04H46.22V44.96H48.38A1.8 1.8 0 0 1 48.38 48.56H40.46A1.8 1.8 0 0 1 40.46 44.96H42.62V19.04H40.46A1.8 1.8 0 0 1 40.46 15.44z",
  transcribing:
    "M10.75 28h0a4 4 0 0 1 4 4v0a4 4 0 0 1 -4 4h0a4 4 0 0 1 -4 -4v0a4 4 0 0 1 4 -4zM21.75 28h0a4 4 0 0 1 4 4v0a4 4 0 0 1 -4 4h0a4 4 0 0 1 -4 -4v0a4 4 0 0 1 4 -4zM32.75 28h0a4 4 0 0 1 4 4v0a4 4 0 0 1 -4 4h0a4 4 0 0 1 -4 -4v0a4 4 0 0 1 4 -4zM43.75 9H54.75A2.5 2.5 0 0 1 54.75 14H51.75V50H54.75A2.5 2.5 0 0 1 54.75 55H43.75A2.5 2.5 0 0 1 43.75 50H46.75V14H43.75A2.5 2.5 0 0 1 43.75 9z",
};

const TrayIcon = ({
  state,
  size,
}: {
  state: TrayIconState;
  size: number | string;
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 64 64"
    className="fill-current"
    xmlns="http://www.w3.org/2000/svg"
  >
    <path fillRule="evenodd" d={PATHS[state]} />
  </svg>
);

export default TrayIcon;
