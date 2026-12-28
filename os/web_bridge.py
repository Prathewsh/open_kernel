"""QEMU COM2 helper. Only public HTTPS GETs, no cookies or host file access."""
import http.client
import ipaddress
import socket
import ssl
import struct
import subprocess
import sys
import threading
from html.parser import HTMLParser
from urllib.parse import urljoin, urlsplit, quote_plus, parse_qs

LIMIT = 24576


def fetch(url, binary):
    for _ in range(5):
        u = urlsplit(url)
        if u.scheme != 'https' or not u.hostname or u.username is not None or u.port not in (None, 443):
            raise ValueError('Use a public HTTPS URL on port 443')
        host = u.hostname.encode('idna').decode()
        # Connect to the address we checked, keeping the hostname for TLS.
        ip = ipaddress.ip_address(socket.gethostbyname(host))
        if not ip.is_global or ip.is_multicast:
            raise ValueError('Private addresses blocked')
        conn = http.client.HTTPSConnection(host, timeout=8, context=ssl.create_default_context())
        try:
            with socket.create_connection((str(ip), 443), timeout=8) as raw:
                conn.sock = conn._context.wrap_socket(raw, server_hostname=host)
                conn.request('GET', (u.path or '/') + ('?' + u.query if u.query else ''),
                             headers={'User-Agent': 'OpenOs/1.0', 'Accept-Encoding': 'identity'})
                response = conn.getresponse()
                if response.status in (301, 302, 303, 307, 308):
                    url = urljoin(url, response.getheader('Location') or '')
                    continue
                if response.status != 200:
                    raise ValueError('HTTP %d' % response.status)
                if binary:
                    data = response.read(LIMIT + 1)
                    if len(data) > LIMIT:
                        raise ValueError('EXE exceeds 24 KiB')
                    return data
                kind = response.headers.get_content_type()
                if kind not in ('text/html', 'text/plain'):
                    raise ValueError('Only HTML and plain text supported')
                text = response.read(512000).decode(response.headers.get_content_charset() or 'utf8', 'replace')
                return url, kind, text
        finally:
            conn.close()
    raise ValueError('Too many redirects')


class Page(HTMLParser):
    def __init__(self, url):
        super().__init__()
        self.url = url
        self.links = []
        self.parts = []
        self.results = []
        self.collect = None
        self.hidden = None

    def handle_starttag(self, tag, attrs):
        if self.hidden:
            return
        if tag == 'td' and 'result-snippet' in (dict(attrs).get('class') or '') and self.results:
            self.collect = 2
        if tag in ('script', 'style', 'svg', 'select', 'noscript'):
            self.hidden = tag
        elif tag in ('p', 'br', 'li', 'h1', 'h2', 'div', 'tr'):
            self.parts.append('\n')
        elif tag == 'a' and len(self.links) < 100:
            href = dict(attrs).get('href')
            if not href or href.startswith('#'):
                return
            target = urljoin(self.url, href)
            u = urlsplit(target)
            if u.hostname in ('duckduckgo.com', 'lite.duckduckgo.com') and u.path == '/l/':
                target = parse_qs(u.query).get('uddg', [target])[0]
            if target.startswith('https://'):
                self.links.append(target)
                self.results.append([target, '', ''])
                self.collect = 1
                self.parts.append('[%d]' % len(self.links))

    def handle_endtag(self, tag):
        if (tag == 'a' and self.collect == 1) or (tag == 'td' and self.collect == 2):
            self.collect = None
        if tag == self.hidden:
            self.hidden = None

    def handle_data(self, data):
        if not self.hidden and data.strip():
            self.parts.append(' '.join(data.split()))
            if self.collect:
                item = self.results[-1]
                item[self.collect] = (item[self.collect] + ' ' + self.parts[-1]).strip()[:160]


class Browser:
    links = ()
    pages = ()
    index = 0

    def request(self, line):
        cmd, _, arg = line.partition(' ')
        if cmd in ('next', 'prev'):
            index = self.index + (1 if cmd == 'next' else -1)
            if not 0 <= index < len(self.pages):
                raise ValueError('No more pages')
            self.index = index
        else:
            if arg.isdecimal() and cmd != 'search':
                if not 1 <= int(arg) <= len(self.links):
                    raise ValueError('Unknown link')
                arg = self.links[int(arg)-1]
            if cmd == 'download':
                return fetch(arg, True)
            if cmd == 'search' or (cmd == 'web' and not arg.startswith('https://')):
                arg = 'https://lite.duckduckgo.com/lite/?q=' + quote_plus(arg)
            url, kind, text = fetch(arg, False)
            page = Page(url)
            if kind == 'text/html':
                page.feed(text)
                page.close()
                text = '\n'.join(s.strip() for s in ' '.join(page.parts).splitlines() if s.strip())
            text = url[:120] + '\n' + text
            text = ''.join(c if ' ' <= c <= '~' or c == '\n' else ' ' for c in text)
            self.links = page.links
            self.pages = [text[i:i+650] for i in range(0, len(text), 650)]
            self.index = 0
        return ('%s\n[%d/%d] prev | next | web N | download N' %
                (self.pages[self.index], self.index+1, len(self.pages))).encode()


class DesktopBrowser:
    """Keep navigation independent of the shell browser."""
    def __init__(self):
        self.history = []
        self.index = -1

    def request(self, action):
        verb, _, value = action.partition(' ')
        if verb in ('back', 'forward'):
            self.index = max(0, min(len(self.history)-1,
                                    self.index + (1 if verb == 'forward' else -1)))
        else:
            search = False
            if verb == 'link':
                url = self.history[self.index][1][int(value)]
            elif verb == 'go' and value:
                search = not value.startswith('https://')
                url = 'https://lite.duckduckgo.com/lite/?q=' + quote_plus(value) if search else value
            else:
                raise ValueError('Enter a search or HTTPS address')
            url, kind, text = fetch(url, False)
            page = Page(url)
            if kind == 'text/html':
                page.feed(text)
                page.close()
            else:
                page.parts.append(text)
            rows, links = [], []
            def add(title, address, detail):
                rows.append((title, address, detail))
                links.append(address)
            if not search:
                import textwrap
                body = ' '.join(' '.join(p for p in page.parts if not (p.startswith('[') and p.endswith(']'))).split())
                lines = textwrap.wrap(body[:3400], 64)
                for i in range(0, len(lines), 3):
                    add(lines[i], '', ' '.join(lines[i+1:i+3]))
            results = page.results
            if search:
                # DuckDuckGo also includes instant answers and repeated source links.
                results = [item for item in results if item[2]] or results
            for target, title, snippet in results:
                if target not in links:
                    add(title or target, target, snippet)
            if not rows:
                add('No results', '', 'Try a different search or address.')
            def field(s, limit):
                return ''.join(c if ' ' <= c <= '~' else ' ' for c in s[:limit])
            output = [field(value if search else url, 116)]
            for title, address, detail in rows:
                row = [field(title, 80), field(address, 90), field(detail, 140)]
                if sum(map(len, output + row)) + len(output) + 3 > 7000:
                    break
                output.extend(row)
            del self.history[self.index+1:]
            self.history.append(('\n'.join(output)+'\n', links))
            self.history = self.history[-12:]
            self.index = len(self.history)-1
        if self.index < 0:
            raise ValueError('No browsing history')
        return self.history[self.index][0].encode()


def serve(sock):
    browser = Browser()
    desktop = DesktopBrowser()
    with sock, sock.makefile('rb') as stream:
        while line := stream.readline(256):
            try:
                command = line.decode('ascii').strip()
                data = desktop.request(command[4:]) if command.startswith('gui ') else browser.request(command)
                status = 0
            except Exception as error:
                data = str(error).encode('ascii', 'replace')[:200]
                status = 1
            sock.sendall(struct.pack('<BH', status, len(data)) + data)


if __name__ == '__main__':
    host, guest = socket.socketpair()
    with guest:
        vm = subprocess.Popen(sys.argv[1:] + ['-chardev', f'socket,id=web,fd={guest.fileno()}',
                                             '-serial', 'chardev:web'], pass_fds=(guest.fileno(),))
    threading.Thread(target=serve, args=(host,), daemon=True).start()
    try:
        sys.exit(vm.wait())
    except KeyboardInterrupt:
        vm.terminate()
        vm.wait()
