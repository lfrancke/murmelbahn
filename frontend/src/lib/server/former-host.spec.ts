import { describe, expect, it } from 'vitest';
import { fromFormerHost } from './former-host';

const config = { formerHosts: 'old.example www.new.example', origin: 'https://new.example' };
const FIREFOX = 'Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0';

function ask(path: string, headers: Record<string, string> = {}, method = 'GET', use = config) {
  const url = new URL(path, 'https://new.example');
  const all = { host: 'old.example', accept: 'text/html', 'user-agent': FIREFOX, ...headers };
  return fromFormerHost(new Request(url, { method, headers: all }), url, use);
}

describe('fromFormerHost', () => {
  it('sends crawlers and tools to the same page', () => {
    const others: Record<string, string>[] = [{ 'user-agent': 'Googlebot/2.1' }, { accept: '*/*' }];
    for (const headers of others) {
      const res = ask('/de/courses?sort=new', headers);
      expect(res?.status).toBe(301);
      expect(res?.headers.get('location')).toBe('https://new.example/de/courses?sort=new');
    }
  });
  it('gives browsers a page that passes on what they keep', async () => {
    const res = ask('/courses?a=1&b="><script>');
    expect(res?.status).toBe(200);
    const html = await res!.text();
    expect(html).toContain('https://new.example/courses?a=1&amp;b=');
    expect(html.match(/<script>/g)).toHaveLength(1);
  });
  it('leaves the API, open tabs, forms and the current address alone', () => {
    expect(ask('/api/set/list')).toBeNull();
    expect(ask('/courses/__data.json')).toBeNull();
    expect(ask('/courses', {}, 'POST')).toBeNull();
    expect(ask('/courses', { host: 'new.example' })).toBeNull();
    expect(ask('/courses', {}, 'GET', { formerHosts: '', origin: '' })).toBeNull();
  });
});
