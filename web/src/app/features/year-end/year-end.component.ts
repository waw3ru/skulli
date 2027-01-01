import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {ClassDto, LearnerDto, YearEndAction, YearEndPlanRequest, YearEndPlanResponse} from '../../core/models';

@Component({
  selector: 'app-year-end',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>End-of-Year Wizard</h1>
      </div>

      <div class="card">
        <h2>Promote, retain or graduate learners</h2>
        <p class="sub">Choose an action for each active learner. History is preserved; no hard deletes.</p>
        <div class="field" style="width:240px; display:inline-block; margin-right:14px;">
          <label>New academic year</label>
          <input [(ngModel)]="newYear" value="2027" />
        </div>
        <div class="actions" style="margin-top:8px;">
          <button class="btn" (click)="createPlan()">Create plan</button>
        </div>
        <div class="error" *ngIf="planErr">{{ planErr }}</div>
        <div class="ok" *ngIf="planOk">{{ planOk }}</div>
      </div>

      <div class="card" *ngIf="planActions.length">
        <h2>Proposed actions</h2>
        <table class="table">
          <thead>
            <tr><th>Learner</th><th>Class</th><th>Action</th><th>Target class</th><th></th></tr>
          </thead>
          <tbody>
            <tr *ngFor="let a of planActions; trackBy: trackAction">
              <td>{{ a.learner_name }}</td><td>{{ a.current_class }}</td>
              <td>
                <select [(ngModel)]="a.action">
                  <option value="promote">Promote</option>
                  <option value="retain">Retain</option>
                  <option value="graduate">Graduate</option>
                </select>
              </td>
              <td>
                <select [(ngModel)]="a.target_class">
                  <option value="">Same class</option>
                  <option *ngFor="let c of classes" [value]="c.label">{{ c.label }}</option>
                </select>
              </td>
              <td><button class="btn small" (click)="removeAction(a.learner_id)">Remove</button></td>
            </tr>
          </tbody>
        </table>
        <div class="actions" style="margin-top:8px;">
          <button class="btn" (click)="executePlan()">Execute year-end</button>
          <button class="btn ghost" (click)="clearPlan()">Clear</button>
        </div>
        <div class="error" *ngIf="execErr">{{ execErr }}</div>
        <div class="ok" *ngIf="execOk">{{ execOk }}</div>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    h2 { font-size: 1.1rem; margin: 0 0 8px 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 4px; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .sub { color: #6b5b63; margin-bottom: 10px; font-size: 0.9rem; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    input, select { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .btn { padding: 8px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn.ghost { background: transparent; border: 1px solid #6b5b63; color: #6b5b63; }
    .btn:hover { filter: brightness(0.95); }
    .actions { display: flex; gap: 8px; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 2px solid #6b2a4a; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .empty { color: #6b5b63; margin-top: 10px; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
    .ok { color: #1e7a34; margin-top: 8px; font-size: 0.85rem; }
  `],
})
export class YearEndComponent implements OnInit {
  learners: LearnerDto[] = [];
  classes: ClassDto[] = [];
  newYear = '2027';
  planActions: YearEndAction[] = [];
  planErr = '';
  planOk = '';
  execErr = '';
  execOk = '';

  constructor(private api: ApiService) {}

  async ngOnInit() {
    [this.learners, this.classes] = await Promise.all([
      this.api.listLearners().then((ls: any[]) => ls.filter((l: any) => !l.archived)),
      this.api.listClasses(),
    ]);
  }

  async createPlan() {
    this.planErr = '';
    this.planOk = '';
    this.planActions = [];
    for (const l of this.learners) {
      this.planActions.push({
        learner_id: l.id,
        learner_name: `${l.first_name} ${l.last_name}`,
        current_class: '—',
        action: 'promote',
        target_class: undefined,
      });
    }
    // fill current class from enrolment - simplify: leave as —
    this.planOk = `Plan created for ${this.planActions.length} learners.`;
  }

  async executePlan() {
    this.execErr = '';
    this.execOk = '';
    if (this.planActions.length === 0) {
      this.execErr = 'Create a plan first.';
      return;
    }
    const req: YearEndPlanRequest = { actions: this.planActions, new_year_name: this.newYear };
    try {
      const res: YearEndPlanResponse = await this.api.yearEndPlan(req);
      if (res.ok) {
        this.execOk = `Year-end complete. New year: ${this.newYear}`;
      } else {
        this.execErr = res.error ?? 'Failed';
      }
    } catch (e: any) {
      this.execErr = e?.message ?? 'Failed';
    }
  }

  removeAction(lid: number) {
    this.planActions = this.planActions.filter(a => a.learner_id !== lid);
  }

  clearPlan() {
    this.planActions = [];
  }

  trackAction = (_: number, a: YearEndAction) => a.learner_id;
}
