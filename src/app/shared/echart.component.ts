import {
  Component,
  DestroyRef,
  ElementRef,
  afterNextRender,
  effect,
  inject,
  input,
  viewChild,
} from '@angular/core';
import * as echarts from 'echarts';
import type { ECharts, EChartsOption } from 'echarts';

@Component({
  selector: 'app-echart',
  standalone: true,
  template: `<div #host class="echart-host" [style.height]="height()"></div>`,
  styles: `
    :host {
      display: block;
      width: 100%;
    }
    .echart-host {
      width: 100%;
      min-height: 180px;
    }
  `,
})
export class EChartComponent {
  readonly options = input.required<EChartsOption>();
  readonly height = input<string>('280px');

  private readonly host = viewChild.required<ElementRef<HTMLDivElement>>('host');
  private readonly destroyRef = inject(DestroyRef);
  private chart: ECharts | null = null;
  private resizeObserver: ResizeObserver | null = null;

  constructor() {
    afterNextRender(() => {
      const el = this.host().nativeElement;
      this.chart = echarts.init(el, undefined, { renderer: 'canvas' });
      this.chart.setOption(this.options(), { notMerge: true });

      if (typeof ResizeObserver !== 'undefined') {
        this.resizeObserver = new ResizeObserver(() => {
          this.chart?.resize();
        });
        this.resizeObserver.observe(el);
      }
    });

    effect(() => {
      const opts = this.options();
      if (this.chart) {
        this.chart.setOption(opts, { notMerge: true });
      }
    });

    this.destroyRef.onDestroy(() => {
      this.resizeObserver?.disconnect();
      this.chart?.dispose();
      this.chart = null;
    });
  }
}
