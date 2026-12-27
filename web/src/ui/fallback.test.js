import { expect, test } from 'bun:test';
import { lackOf } from '../needs';
import { adviceFor } from './advice';

const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const ANDROID = 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko)';
const MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15';
const advice = (userAgent, { lack = 'webgpu', maxTouchPoints = 5, isTelegram = false } = {}) => adviceFor({ userAgent, maxTouchPoints, isTelegram }, lack);

test('apps with a browser of their own are named, with the way out of them', () => {
  const x = advice(`${IPHONE} Mobile/15E148 Twitter for iPhone/10.42`);
  expect(x.heading).toBe('Open in Safari');
  expect(x.text).toContain('X shows this page');
  expect(x.text).toContain('26');
  for (const [mark, name] of [['Instagram 330.0', 'Instagram'], ['[FBAN/FB4A;FBAV/465.0]', 'Facebook'], ['Telegram-Android/11.4', 'Telegram'], ['TwitterAndroid', 'X']]) {
    const { heading, text } = advice(`${ANDROID.replace(')', '; wv)')} Version/4.0 Chrome/126.0 Mobile Safari/537.36 ${mark}`);
    expect(heading).toBe('Open in Chrome');
    expect(text).toStartWith(`${name} shows this page`);
  }
  expect(advice(IPHONE, { isTelegram: true }).text).toStartWith('Telegram shows');
  expect(advice(`${ANDROID.replace(')', '; wv)')} Chrome/126.0`).text).toStartWith('An app shows');
});

test('other browsers get the one that has WebGPU, and that one gets an update', () => {
  expect(advice(`${ANDROID} Chrome/118.0 Mobile Safari/537.36`).heading).toBe('Update Chrome');
  expect(advice(`Mozilla/5.0 (Android 14; Mobile; rv:127.0) Gecko/127.0 Firefox/127.0`).heading).toBe('Open in Chrome');
  expect(advice(`${ANDROID} SamsungBrowser/25.0 Chrome/121.0 Mobile Safari/537.36`).heading).toBe('Open in Chrome');
  expect(advice(`${IPHONE} CriOS/126.0 Mobile/15E148 Safari/604.1`).heading).toBe('Open in Safari');
  expect(advice(`${IPHONE} Version/17.5 Mobile/15E148 Safari/604.1`).heading).toBe('Update your device');
  // An iPad calls itself a Mac.
  expect(advice(MAC).heading).toBe('Update your device');
});

test('a computer is sent to Chrome or Edge; without shared memory a reload comes first', () => {
  expect(advice(MAC, { maxTouchPoints: 0 }).heading).toBe('Open in Chrome or Edge');
  expect(advice(MAC, { maxTouchPoints: 0, lack: 'memory' }).heading).toBe('Reload the page');
});

test('only what the browser can do decides whether the page runs', () => {
  const able = { navigator: { gpu: {} }, crossOriginIsolated: true, SharedArrayBuffer };
  expect(lackOf(able)).toBe(null);
  expect(lackOf({ ...able, navigator: {} })).toBe('webgpu');
  expect(lackOf({ ...able, crossOriginIsolated: false })).toBe('memory');
  expect(lackOf({ ...able, SharedArrayBuffer: undefined })).toBe('memory');
});
