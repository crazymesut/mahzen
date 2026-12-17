import { mount } from "svelte";
import Panel from "./panel/Panel.svelte";
import "./styles/base.css";

const target = document.getElementById("app");
if (!target) throw new Error("index.html içinde #app öğesi bulunamadı.");

mount(Panel, { target });
