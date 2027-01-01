import {Pipe, PipeTransform} from '@angular/core';

@Pipe({ name: 'money', standalone: true })
export class MoneyPipe implements PipeTransform {
  transform(minor: number | null | undefined): string {
    const v = minor ?? 0;
    const abs = Math.abs(v) / 100;
    const sign = v < 0 ? '-' : '';
    return `${sign}$${abs.toFixed(0)}`;
  }
}
