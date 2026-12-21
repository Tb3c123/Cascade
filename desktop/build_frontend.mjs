import { execSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const frontendDir = resolve(here, "../frontend");
const outDir = resolve(here, "dist");

execSync("npm run build", {
  cwd: frontendDir,
  stdio: "inherit",
  env: { ...process.env, CASCADE_DIST_DIR: outDir },
});
