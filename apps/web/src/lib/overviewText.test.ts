import { describe, expect, it } from 'vitest';
import { formatCount, formatRatio } from './overviewText';

describe('overviewText helpers', () => {
  it('renders empty or non-positive bases as "— (no records yet)" without NaN/Infinity/0%', () => {
    expect(formatRatio(0, 0)).toBe('— (no records yet)');
    expect(formatRatio(3, 0)).toBe('— (no records yet)');
    expect(formatRatio(1, -5)).toBe('— (no records yet)');
    expect(formatRatio(Number.NaN, 10)).toBe('— (no records yet)');
  });

  it('formats valid ratios with rounded percentages and optional window labels', () => {
    expect(formatRatio(1, 3)).toBe('1 of 3 (33%)');
    expect(formatRatio(2, 3)).toBe('2 of 3 (67%)');
    expect(formatRatio(5, 5, 'All received records to date')).toBe(
      '5 of 5 (100%) · All received records to date',
    );
  });

  it('formats counts cleanly', () => {
    expect(formatCount(0)).toBe('0');
    expect(formatCount(1250)).toBe('1,250');
    expect(formatCount(Number.NaN)).toBe('0');
  });
});
