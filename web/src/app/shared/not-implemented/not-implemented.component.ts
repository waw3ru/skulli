import {Component, inject} from '@angular/core';
import {ActivatedRoute} from '@angular/router';

@Component({
  selector: 'app-not-implemented',
  standalone: true,
  template: `
    <div class="ni">
      <h1>{{ title }} — Screen not yet built</h1>
      <p>This screen is scheduled for a later delivery phase.</p>
    </div>
  `,
  styles: [`
    .ni { text-align: center; padding: 60px 20px; color: #6b5b63; }
    .ni h1 { color: #2b1b2a; margin-bottom: 8px; }
  `],
})
export class NotImplementedComponent {
  readonly route = inject(ActivatedRoute);
  get title() { return this.route.snapshot.data['title'] ?? 'Screen'; }
}
