/** Lanty's mascot; the outline and face follow the theme (`mascot-line`). */
const LantyMascot = ({ className = "" }: { className?: string }) => {
  return (
    <svg
      viewBox="0 0 151 165"
      className={className}
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
    >
      {/* Legs */}
      <path
        d="M54 140v18M97 140v18"
        className="stroke-mascot-line"
        strokeWidth="8"
        strokeLinecap="round"
      />
      <rect
        x="9"
        y="14"
        width="133"
        height="130"
        rx="44"
        fill="#a3e635"
        className="stroke-mascot-line"
        strokeWidth="7"
      />
      {/* Highlight */}
      <path
        d="M32 52c3-10 10-16 20-18"
        stroke="#fff"
        strokeWidth="7"
        strokeLinecap="round"
      />
      {/* Eyes, as sound bars */}
      <rect x="50" y="58" width="13" height="32" rx="6.5" fill="#17200a" />
      <rect x="88" y="58" width="13" height="32" rx="6.5" fill="#17200a" />
      <path
        d="M58 106c10 12 25 12 35 0"
        stroke="#17200a"
        strokeWidth="7"
        strokeLinecap="round"
      />
    </svg>
  );
};

export default LantyMascot;
