import { describe, expect, it } from 'vitest';
import { parse, parseInline, safeHref } from './markdown';
import { messageOk, normalizeUsername, passwordOk } from './rules';

describe('markdown-lite', () => {
  it('parses the supported syntax', () => {
    expect(parseInline('a **b** *c* `d` ||e||')).toEqual([
      { k: 'text', v: 'a ' }, { k: 'bold', c: [{ k: 'text', v: 'b' }] }, { k: 'text', v: ' ' },
      { k: 'italic', c: [{ k: 'text', v: 'c' }] }, { k: 'text', v: ' ' }, { k: 'code', v: 'd' }, { k: 'text', v: ' ' },
      { k: 'spoiler', c: [{ k: 'text', v: 'e' }] }
    ]);
    expect(parse('> q1\n> q2\nafter')).toEqual([{ k: 'quote', c: [[{ k: 'text', v: 'q1' }], [{ k: 'text', v: 'q2' }]] }, { k: 'p', c: [{ k: 'text', v: 'after' }] }]);
    expect(parse('```\nlet a = **1**\n```')).toEqual([{ k: 'pre', v: 'let a = **1**' }]);
  });
  it('keeps markup characters as text, never as HTML', () => {
    const payloads = ['<script>alert(1)</script>', '<img src=x onerror=alert(1)>', '"><svg onload=alert(1)>', '&lt;b&gt;'];
    for (const p of payloads) {
      const flat = JSON.stringify(parse(p));
      expect(flat).toContain('"k":"text"');
      expect(parse(p).every((b) => b.k === 'p')).toBe(true);
    }
  });
  it('only links http and https', () => {
    expect(safeHref('https://example.org/a?b=1')).toBe('https://example.org/a?b=1');
    for (const bad of ['javascript:alert(1)', 'data:text/html,<script>1</script>', 'vbscript:x', 'file:///etc/passwd', 'ftp://x.org', '//evil.org']) expect(safeHref(bad)).toBeNull();
    expect(parseInline('see javascript:alert(1) now')).toEqual([{ k: 'text', v: 'see javascript:alert(1) now' }]);
  });
  it('links bare URLs and leaves trailing punctuation out', () => {
    expect(parseInline('go to https://example.org/x.')).toEqual([{ k: 'text', v: 'go to ' }, { k: 'link', href: 'https://example.org/x', v: 'https://example.org/x' }, { k: 'text', v: '.' }]);
  });
  it('terminates on pathological input', () => {
    const t = Date.now();
    parse('*'.repeat(5000) + '`'.repeat(5000) + '|'.repeat(5000) + '> '.repeat(2000));
    expect(Date.now() - t).toBeLessThan(2000);
  });
});

describe('rules', () => {
  it('normalizes usernames like the server', () => {
    expect(normalizeUsername('Bob_1.x-y')).toEqual({ ok: true, name: 'bob_1.x-y' });
    expect(normalizeUsername('ab')).toEqual({ ok: false, error: 'too_short' });
    expect(normalizeUsername('a'.repeat(33))).toEqual({ ok: false, error: 'too_long' });
    expect(normalizeUsername('bob smith')).toEqual({ ok: false, error: 'bad_char' });
    expect(normalizeUsername('bøb')).toEqual({ ok: false, error: 'bad_char' });
  });
  it('checks password and message size in bytes', () => {
    expect(passwordOk('short')).toBe(false);
    expect(passwordOk('longenough')).toBe(true);
    expect(messageOk('x'.repeat(4000))).toBe(true);
    expect(messageOk('é'.repeat(2001))).toBe(false);
    expect(messageOk('   ')).toBe(false);
  });
});
