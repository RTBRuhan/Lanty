/** Lanty's mark: sound bars turning into a text cursor. */
const LantyMark = ({
  width,
  height,
}: {
  width?: number | string;
  height?: number | string;
  // The sidebar passes a className for its icons; the mark ignores it.
  className?: string;
}) => (
  <svg
    width={width || 64}
    height={height || 64}
    viewBox="0 0 64 64"
    className="fill-current"
    xmlns="http://www.w3.org/2000/svg"
  >
    <path d="M11.75 24h0a3 3 0 0 1 3 3v10a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-10a3 3 0 0 1 3 -3zM21.75 14h0a3 3 0 0 1 3 3v30a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-30a3 3 0 0 1 3 -3zM31.75 21h0a3 3 0 0 1 3 3v16a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-16a3 3 0 0 1 3 -3zM43.75 9H54.75A2.5 2.5 0 0 1 54.75 14H51.75V50H54.75A2.5 2.5 0 0 1 54.75 55H43.75A2.5 2.5 0 0 1 43.75 50H46.75V14H43.75A2.5 2.5 0 0 1 43.75 9z" />
  </svg>
);

export default LantyMark;
