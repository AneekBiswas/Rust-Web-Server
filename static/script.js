const button = document.getElementById("pingBtn");
const presentationButton = document.getElementById("presentationBtn");
const status = document.getElementById("status");

button?.addEventListener("click", () => {
  const now = new Date().toLocaleTimeString();
  status.textContent = `JavaScript Check. Clicked at ${now}.`;
});

presentationButton?.addEventListener("click", () => {
  window.open("https://canva.link/20jh7lgp0qu7wor", "_blank", "noopener,noreferrer");
});
