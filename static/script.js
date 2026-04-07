const button = document.getElementById("pingBtn");
const presentationButton = document.getElementById("presentationBtn");
const status = document.getElementById("status");

button?.addEventListener("click", () => {
  const now = new Date().toLocaleTimeString();
  status.textContent = `JavaScript is running. Clicked at ${now}.`;
});

presentationButton?.addEventListener("click", () => {
  window.open("https://canva.com", "_blank", "noopener,noreferrer");
});
