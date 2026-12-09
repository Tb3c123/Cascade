/** @type {import('tailwindcss').Config} */
module.exports = {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  darkMode: ["selector", "[data-theme='dark']"],
  theme: {
    extend: {
      colors: {
        bg: "var(--bg)",
        surface: "var(--surface)",
        card: "var(--card)",
        elevated: "var(--elevated)",
        hover: "var(--hover)",
        border: "var(--border)",
        text: {
          DEFAULT: "var(--text)",
          2: "var(--text-2)",
          3: "var(--text-3)",
        },
        cli: {
          agy: "var(--agy)",
          claude: "var(--claude)",
          codex: "var(--codex)",
        },
      },
    },
  },
  plugins: [],
};
