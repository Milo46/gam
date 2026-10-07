import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "path";

export default defineConfig({
    clearScreen: false,
    plugins: [react()],
    resolve: {
        alias: {
            "@": path.resolve(__dirname, "./src"),
        }
    },
    server: {
        host: "0.0.0.0",
        port: 3000,
        allowedHosts: true,
        watch: {
            usePolling: true,
        },
        proxy: {
            "/v2": {
                target: process.env.VITE_BACKEND_URL || "http://backend:5000",
                changeOrigin: true,
                secure: false,
            }
        }
    }
});
