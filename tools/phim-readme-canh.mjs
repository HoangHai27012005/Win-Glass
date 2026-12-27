// Kịch bản từng đoạn: canh [lúc, cảnh, nền], tro [lúc, đích, việc], phim [từ, tới, phím, các lần nhấn], nhin [x, y, rộng].
// Tên cảnh là tên file json do bài thử ghi ra. `a+b@x,y,z` đặt cửa sổ b lên trên a.
const day = (t, buoc, ten) => ten.map((n, i) => [+(t + i * buoc).toFixed(3), n]);
const so = (pre, a, b, k = 1, dai = 2) => Array.from({ length: Math.floor((b - a) / k) + 1 }, (_, i) => pre + String(a + i * k).padStart(dai, '0'));
const GIUA = [320, 0, 800], cua = (n, r = 'f-rest') => `${r}+${n}@230,96,1`, caiDat = (n, r = 'f-rest') => `${r}+${n}@270,100,1`;
export default {
  tour: {
    dai: 13.4, canh: [[0, 'f-rest'], [1, 'f-home'], [3, 'f-rest'], [3.5, 'f-start'], ...day(4.3, .1, so('f-find-', 0, 3)), [5.7, 'f-rest'], [6.6, 'f-control'], ...day(7.5, .05, so('f-vol-', 50, 80, 3)), [8.9, 'f-rest'], [9.5, 'f-notice'], [10.4, 'f-reply'], [12.4, 'f-rest']],
    tro: [[.1, [980, 420]], [.95, 'f-rest:Pill'], [2.2, [640, 330]], [2.9, [1150, 560]], [6.55, 'f-rest:Status', 'bam'], [7.45, 'f-control:Volume:.5', 'giu'], [8.05, 'f-control:Volume:.8', 'keo'], [8.8, [900, 640], 'bam'], [10.3, 'f-notice:Pill'], [12.3, [1000, 560], '', .6]],
    phim: [[3.3, 4.3, ['⊞ Win']]],
  },
  bar: {
    dai: 11.4, nhin: [560, 0, 880], canh: [[0, 'f-rest'], [.9, 'f-preview'], [3, 'f-rest'], [3.6, 'f-appmenu'], [5.6, 'f-rest'], [6.3, 'f-tray'], [8.1, 'f-rest'], [8.7, 'f-quick'], [10.6, 'f-rest']],
    tro: [[.1, [1050, 330]], [.85, 'f-rest:Visual Studio Code'], [1.9, 'f-preview:login'], [2.9, [1000, 420]], [3.5, 'f-rest:Visual Studio Code', 'bam'], [4.6, 'f-appmenu:New window'], [5.5, [1100, 430], 'bam'], [6.2, 'f-rest:Hidden icons', 'bam'], [8, [1050, 420], 'bam'], [8.6, 'f-rest:Start', 'bam'], [9.6, [885, 190]], [10.5, [1050, 420], 'bam', .5]],
  },
  pill: { dai: 14.5, cao: 220, nhin: [420, 0, 600], canh: day(0, 1.6, ['f-rest', 'f-notice', 'f-p-volume', 'f-p-headset', 'f-p-download', 'f-p-done', 'f-p-code', 'f-p-agent', 'f-focus-pill-6']) },
  pages: {
    dai: 13.6, cao: 1000, nhin: [200, 0, 1040], canh: [[0, 'f-home'], [1.4, 'f-timer'], [2.8, 'f-home'], [3.6, 'f-shelf'], [5, 'f-home'], [5.8, 'f-layouts'], [7.2, 'f-home'], [8, 'f-todos'], [9.4, 'f-home'], [10.2, 'f-code'], [12, 'f-home']],
    tro: [[.1, [900, 640]], [1.3, 'f-home:Timer', 'bam'], [2.7, 'f-timer:Back', 'bam'], [3.5, 'f-home:File shelf', 'bam'], [4.9, 'f-shelf:Back', 'bam'], [5.7, 'f-home:Window layouts', 'bam'], [7.1, 'f-layouts:Back', 'bam'], [7.9, 'f-home:To-do', 'bam'], [9.3, 'f-todos:Back', 'bam'], [10.1, 'f-home:Coding time', 'bam'], [11.9, 'f-code:Back', 'bam'], [13, [900, 640], '', .3]],
  },
  notifications: {
    dai: 8.4, nhin: GIUA, canh: [[0, 'f-rest'], [.6, 'f-notice'], [1.9, 'f-reply'], ...day(3, .07, so('f-reply-', 0, 26)), [6.1, 'f-rest'], [6.9, 'f-notices']],
    tro: [[.2, [900, 380]], [1.8, 'f-notice:Pill'], [2.8, [650, 130], 'bam'], [6, 'f-reply-26:Send', 'bam'], [6.8, 'f-rest:Pill', '', 1]],
  },
  start: {
    dai: 12.6, nhin: [200, 0, 1040], canh: [[0, 'f-rest'], [.6, 'f-start'], ...day(2, .12, so('f-find-', 0, 3)), [3.9, 'f-start'], ...day(4.3, .09, so('f-calc-', 0, 9)), [6.6, 'f-start'], ...day(7, .08, so('f-event-', 0, 15)), [9.8, 'f-start'], [10.5, 'f-all'], [12.2, 'f-rest']],
    phim: [[.3, 1.4, ['⊞ Win']]], tro: [[9.8, [820, 420]], [10.4, 'f-start:All apps', 'bam', .9]],
  },
  switcher: {
    dai: 7.6, nhin: [120, 0, 1200], canh: [[0, 'f-rest'], ...day(.6, .6, ['f-switch-1', 'f-switch-2', 'f-switch-3', 'f-switch-4']), [3.2, 'f-switch-0'], ...day(4.2, .16, ['f-switch-t0', 'f-switch-t1', 'f-switch-t2', 'f-switch-t3']), [6.4, 'f-rest']],
    phim: [[.3, 3.6, ['Alt', 'Tab'], [.6, 1.2, 1.8, 2.4, 3.2]], [4, 6.2, ['e', 'd', 'g', 'e'], [4.7]]],
  },
  control: {
    dai: 13, nhin: [400, 0, 1040], canh: [[0, 'f-rest'], [.8, 'f-control'], ...day(1.9, .06, so('f-vol-', 50, 80, 3)), [3.4, 'f-night'], [4.6, 'f-wifi'], [6.4, 'f-bluetooth'], [8.2, 'f-sound'], [10, 'f-display'], [11.8, 'f-rest']],
    tro: [[.1, [900, 400]], [.7, 'f-rest:Status', 'bam'], [1.85, 'f-control:Volume:.5', 'giu'], [2.6, 'f-control:Volume:.8', 'keo'], [3.3, 'f-vol-80:Quiet', 'bam'], [4.5, 'f-night:Open Wi-Fi', 'bam'], [5.6, [960, 420]], [11.7, [900, 560], 'bam', .6]],
  },
  coding: {
    dai: 11.6, nhin: [0, 0, 1000], canh: [[0, 'f-rest'], [.8, 'f-cardproject'], [2.8, 'f-github'], [4.9, 'f-cardquota'], [7.2, 'f-machine'], [9.2, 'f-rest'], [9.7, 'f-ports'], [11.3, 'f-rest']],
    tro: [[.1, [500, 420]], [.7, 'f-rest:Git', 'bam'], [2.7, 'f-rest:GitHub', 'bam'], [4.8, 'f-rest:AI usage', 'bam'], [7.1, 'f-rest:CPU', 'bam'], [9.1, [560, 560], 'bam'], [9.6, 'f-rest:Pill', '', 1]],
  },
  agents: {
    dai: 8, nhin: GIUA, canh: [[0, 'f-rest'], [.8, 'f-p-agent'], [2.4, 'f-agents'], [4.6, 'f-rest'], [5.6, 'f-p-agent-done'], [7.4, 'f-rest']],
    tro: [[.3, [900, 420]], [2.3, 'f-p-agent:Pill'], [3.4, 'f-agents:Add the'], [4.5, [940, 520], '', .6]],
  },
  chat: {
    dai: 8.6, nhin: [160, 0, 1120], canh: [[0, 'f-rest'], [.6, 'f-chat'], ...day(1.3, .09, so('f-ask-', 1, 43, 3)), [3, 'f-chat-sent'], ...day(3.7, .22, so('f-answer-', 0, 9, 1, 1)), [8.3, 'f-rest']],
    phim: [[.3, 1.3, ['Alt', 'C']]],
  },
  terminal: { dai: 8.4, nhin: [200, 0, 1040], canh: [[0, 'f-rest'], [.6, 'f-rest+term-00'], ...day(1.3, .07, so('f-rest+term-', 1, 20)), [2.9, 'f-rest+term-21'], ...day(4.1, .08, so('f-rest+term-', 22, 31)), [5.2, 'f-rest+term-32'], [5.7, 'f-rest+term-33'], [6.5, 'f-rest+term-34'], [6.6, 'f-rest+term-35'], [8, 'f-rest']], phim: [[.3, 1.3, ['⊞ Win', '`']]] },
  taskmgr: {
    dai: 13.4, nhin: [140, 60, 1160], canh: [[0, cua('tm-procs')], [2, cua('tm-perf')], ...day(2.7, .7, so('tm-perf-', 0, 5, 1, 1).map(n => cua(n))), [7.2, cua('tm-history')], [9.3, cua('tm-conn')], [11.3, cua('tm-startup')]],
    tro: [[.2, [900, 560]], [1.9, `${cua('tm-procs')}:Performance`, 'bam'], [3.4, [860, 520]], [7.1, `${cua('tm-procs')}:History`, 'bam'], [9.2, `${cua('tm-procs')}:Connections`, 'bam'], [11.2, `${cua('tm-procs')}:Startup`, 'bam'], [12.4, [860, 520], '', .5]],
  },
  clipboard: {
    dai: 11.2, nhin: [300, 0, 840], canh: [[0, 'f-rest'], [.6, 'f-clips'], ...day(1.8, .16, so('f-clips-q', 0, 2, 1, 1)), [3.6, 'f-clips'], [4.4, 'f-clips-code'], [5.6, 'f-clips-image'], [6.8, 'f-clips'], [7.6, 'f-clips-look'], [8.9, 'f-clips-fix'], [10.9, 'f-rest']],
    phim: [[.3, 1.4, ['⊞ Win', 'V']]], tro: [[3.6, [900, 560]], [4.3, 'f-clips:Code', 'bam'], [5.5, 'f-clips-code:Images', 'bam'], [6.7, 'f-clips-image:All', 'bam'], [7.5, 'f-clips:Preview', 'bam'], [8.8, 'f-clips-look:Format JSON', 'bam'], [10.2, [760, 330], '', .5]],
  },
  screenshots: {
    dai: 9.4, canh: [[0, 'f-rest+snap-base'], ...day(1, .07, so('f-rest+snap-drag-', 1, 10)), [2.3, 'f-rest+snap-mark-0'], [3.2, 'f-rest+snap-mark-1'], [4, 'f-rest+snap-mark-2'], [4.8, 'f-rest+snap-mark-3'], [5.6, 'f-rest+snap-mark-4'], [6.4, 'f-rest+snap-mark-5'], [8.4, 'f-p-snap']],
    phim: [[.3, 1.1, ['PrtSc']]], tro: [[.4, [200, 300]], [.95, [56, 116], 'giu'], [1.7, [980, 560], 'keo', .2]],
  },
  files: {
    dai: 8.2, nhin: [200, 0, 1040], canh: [[0, 'f-sort'], [2.2, 'f-sort-done'], [4, 'f-rest'], ...day(4.5, .28, so('f-dl-', 0, 8, 1, 1))],
    tro: [[.4, [940, 420]], [2.1, 'f-sort:Move', 'bam', .6]],
  },
  cleanup: {
    dai: 9, nhin: [140, 0, 1160], canh: [...day(0, .3, so('f-sweep-', 0, 6, 1, 1)), [3.3, 'f-sweep-pick'], [4.9, 'f-sweep-sure'], [6.3, 'f-sweep-done'], [8.6, 'f-rest']],
    tro: [[1.8, [1000, 560]], [3.2, 'f-sweep-6:Cargo', 'bam'], [4.8, 'f-sweep-pick:Clean', 'bam'], [6.2, 'f-sweep-pick:Clean', 'bam', .5]],
  },
  focus: {
    dai: 9.4, nhin: GIUA, canh: [[0, 'f-focus'], ...day(1.8, 1.2, so('f-focus-', 1, 4, 1, 1)), ...day(6.6, 1, so('f-focus-pill-', 5, 7, 1, 1))],
    tro: [[.3, [900, 520]], [1.7, 'f-focus:25 min', 'bam'], [2.8, [900, 520], '', .5]],
  },
  themes: { dai: 11.6, canh: [[0, 'f-wall-cole', 'cole'], [1.5, 'f-wall-agapanthus', 'agapanthus'], [3, 'f-wall-bierstadt', 'bierstadt'], [4.5, 'f-wall-pourville', 'pourville'], [6, 'f-look-deep-tide', 'pourville'], [7.1, 'f-look-vampire', 'pourville'], [8.2, 'f-look-glacier', 'pourville'], [9.3, 'f-look-sage', 'pourville'], [10.4, 'f-look-obsidian', 'pourville']] },
  settings: {
    dai: 11.6, nhin: [160, 60, 1120], canh: [[0, caiDat('s-Bar')], [1.6, caiDat('s-Look')], [3.2, caiDat('s-Pill')], [4.8, caiDat('s-Alerts')], [6.4, caiDat('s-Privacy')], ...day(8, .1, so('s-find-', 0, 7, 1, 1).map(n => caiDat(n)))],
    tro: [[.2, [820, 560]], [1.5, `${caiDat('s-Bar')}:Size and colors`, 'bam'], [3.1, `${caiDat('s-Bar')}:Pill panel`, 'bam'], [4.7, `${caiDat('s-Bar')}:Notifications`, 'bam'], [6.3, `${caiDat('s-Bar')}:Privacy`, 'bam'], [7.7, [360, 190], 'bam', .6]],
  },
};
