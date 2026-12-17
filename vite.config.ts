import solidPlugin from "@solidjs/vite-plugin";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [solidPlugin()],
  build: { target: "es2022", cssCodeSplit: true },
  server: { strictPort: true, port: 1420 },
});
