// Local wall-clock text of an epoch time: gate history shows the times the person reading it lives in, not UTC.
const two = (n) => String(n).padStart(2, '0');

// "MM-DD HH:MM" (seconds with `withSeconds`), in the local time zone.
export const localStamp = (ms, withSeconds = false) => {
  const d = new Date(ms);
  const base = `${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
  return withSeconds ? `${base}:${two(d.getSeconds())}` : base;
};
