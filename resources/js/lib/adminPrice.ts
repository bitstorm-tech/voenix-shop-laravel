const moneyFormatter = new Intl.NumberFormat('de-DE', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
});

export function parseGermanDecimal(value: string): number | null {
    const compactValue = value.trim().replace(/\s/g, '');

    if (compactValue === '') {
        return 0;
    }

    const lastComma = compactValue.lastIndexOf(',');
    const lastDot = compactValue.lastIndexOf('.');
    const decimalSeparator = lastComma > lastDot ? ',' : lastDot > -1 ? '.' : null;
    const normalized =
        decimalSeparator === ','
            ? compactValue.replace(/\./g, '').replace(',', '.')
            : decimalSeparator === '.'
              ? compactValue.replace(/,/g, '')
              : compactValue;

    if (!/^-?\d+(\.\d+)?$/.test(normalized)) {
        return null;
    }

    const parsedValue = Number(normalized);
    return Number.isFinite(parsedValue) ? parsedValue : null;
}

export function formatCents(value: number) {
    return moneyFormatter.format(value / 100);
}
