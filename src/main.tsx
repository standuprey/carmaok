import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import logo from "@/assets/carmaoke.png";

const favicon = document.createElement("link");
favicon.rel = "icon";
favicon.type = "image/png";
favicon.href = logo;
document.head.appendChild(favicon);
document.documentElement.classList.add("carma-dark");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
