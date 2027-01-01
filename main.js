import init, { start, frame, net_event, bots } from './pkg/party.js';
import { setHandler } from './glue.js';

init().then(() => {
  setHandler(net_event);
  start();
  window.bots = bots;
  const loop = () => { frame(); requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
  // Animation frames stop in a hidden tab; the game should not.
  setInterval(() => document.hidden && frame(), 100);
}).catch(error => {
  document.getElementById('status').textContent = 'The game didn\'t load. Refresh the page';
  console.error(error);
});
