const http = require('http'), fs = require('fs'), path = require('path'), os = require('os');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' };

http.createServer((req, res) => {
  let url = req.url.split('?')[0];
  if (url.endsWith('/')) url += 'index.html';
  const file = path.join(__dirname, path.normalize(url));
  const type = types[path.extname(file)];
  const hidden = file.includes(path.sep + 'party-src' + path.sep);
  if (!type || hidden || !file.startsWith(__dirname + path.sep) || !fs.existsSync(file)) { res.writeHead(404); return res.end('Not found'); }
  res.writeHead(200, { 'Content-Type': type + (type === 'application/wasm' ? '' : '; charset=utf-8') });
  fs.createReadStream(file).pipe(res);
}).listen(3000, '0.0.0.0', () => {
  console.log('On this PC:      http://localhost:3000');
  for (const n of Object.values(os.networkInterfaces()).flat())
    if (n.family === 'IPv4' && !n.internal) console.log('Same Wi-Fi:      http://' + n.address + ':3000');
});
