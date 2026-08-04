/// <reference types="vitest/config" />
import path from "path"
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import { defineConfig } from "vite"

// https://vite.dev/config/
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    chunkSizeWarningLimit: 600,
    rolldownOptions: {
      output: {
        codeSplitting: {
          minSize: 0,
          groups: [
            {
              name: "codemirror",
              test: /node_modules[\\/](@codemirror|@lezer)([\\/]|$)/,
              priority: 20,
            },
            {
              name: "react-vendor",
              test: /node_modules[\\/](react|react-dom|scheduler)([\\/]|$)/,
              priority: 20,
            },
            {
              name: "markdown",
              test: /node_modules[\\/](markdown-it|linkify-it|mdurl|uc\.micro|entities|punycode\.js)([\\/]|$)/,
              priority: 20,
            },
            {
              name: "schema",
              test: /node_modules[\\/](yaml|zod)([\\/]|$)/,
              priority: 20,
            },
            {
              name: "radix-ui",
              test: /node_modules[\\/](radix-ui|@radix-ui|@floating-ui)([\\/]|$)/,
              priority: 20,
            },
            {
              name: "i18n",
              test: /node_modules[\\/](i18next|react-i18next)([\\/]|$)/,
              priority: 20,
            },
            {
              name: "icons",
              test: /node_modules[\\/]@hugeicons([\\/]|$)/,
              priority: 20,
            },
            { name: "misc-vendor", test: /node_modules/, priority: 0 },
          ],
        },
      },
    },
  },
  test: {
    globals: true,
    environment: "jsdom",
    include: ["src/**/test/**/*.test.{ts,tsx}", "src/**/*.test.{ts,tsx}"],
  },
})
