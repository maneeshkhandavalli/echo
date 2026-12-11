import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Indicator } from "./Indicator";
import "./overlay.css";

const root = document.getElementById("root");
if (!root) throw new Error("missing #root");

createRoot(root).render(
  <StrictMode>
    <Indicator />
  </StrictMode>,
);
