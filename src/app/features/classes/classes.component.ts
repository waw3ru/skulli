import { Component, ElementRef, OnInit, ViewChild, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { ActivatedRoute, Router } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import { AdminLists, ClassDetail, ClassListItem } from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-classes',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Classes</h1>
          <p class="subtitle">{{ classes().length }} classes · manage grade, stream, teacher, room, and enrolled learners.</p>
        </div>
        <div class="head-actions">
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportAs('csv')">Export CSV</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportAs('xlsx')">Export XLSX</button>
          @if (canEdit()) {
            <button type="button" class="btn btn-copper btn-sm" (click)="startNew()">+ Add Class</button>
          }
        </div>
      </div>

      @if (error()) { <div class="banner banner-error" role="alert">{{ error() }}</div> }
      @if (notice()) { <div class="banner banner-success" role="status">{{ notice() }}</div> }

      <div class="split-layout">
        <section class="card list-pane">
          <search>
            <input type="search" [(ngModel)]="search" (input)="loadList()" placeholder="Search classes…" class="search-input" />
          </search>
          <div class="table-wrapper list-scroll" tabindex="0" role="region" aria-label="Classes list">
            <table class="data-table">
              <thead>
                <tr><th>Class</th><th>Grade</th><th>Teacher</th><th class="num">N</th><th class="num">Att.</th><th class="num">Avg</th></tr>
              </thead>
              <tbody>
                @for (c of classes(); track c.id) {
                  <tr class="click-row" [class.selected]="selectedId() === c.id" (click)="selectClass(c.id)">
                    <th>{{ c.code }}</th>
                    <td>{{ c.grade_name }}</td>
                    <td>{{ c.teacher_name || '—' }}</td>
                    <td class="num">{{ c.learner_count }}</td>
                    <td class="num">{{ c.attendance_pct !== null ? (c.attendance_pct * 100).toFixed(0) + '%' : '-' }}</td>
                    <td class="num">{{ c.term_average !== null ? c.term_average.toFixed(1) : '-' }}</td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
        </section>

        <section class="card">
          <h2>{{ isNew() ? 'New Class' : ('Class ' + form.code) }}</h2>
          <form class="form-grid" (ngSubmit)="save()">
            <div class="field">
              <label for="c-code">Class Code *</label>
              <input id="c-code" name="code" [(ngModel)]="form.code" required [disabled]="!canEdit()" />
            </div>
            <div class="field">
              <label for="c-grade">Grade *</label>
              <select id="c-grade" name="grade_id" [(ngModel)]="form.grade_id" required [disabled]="!canEdit()">
                @for (g of lists()?.grades || []; track g.id) {
                  <option [ngValue]="g.id">{{ g.name }}</option>
                }
              </select>
            </div>
            <div class="field">
              <label for="c-stream">Stream</label>
              <input id="c-stream" name="stream" [(ngModel)]="form.stream" [disabled]="!canEdit()" />
            </div>
            <div class="field">
              <label for="c-teacher">Class Teacher</label>
              <select id="c-teacher" name="class_teacher_id" [(ngModel)]="form.class_teacher_id" [disabled]="!canEdit()">
                <option [ngValue]="null">— None —</option>
                @for (t of lists()?.teachers || []; track t.id) {
                  <option [ngValue]="t.id">{{ t.name }}</option>
                }
              </select>
            </div>
            <div class="field">
              <label for="c-room">Room</label>
              <input id="c-room" name="room" [(ngModel)]="form.room" [disabled]="!canEdit()" />
            </div>
            <div class="field span-2">
              <label for="c-notes">Notes</label>
              <textarea id="c-notes" name="notes" rows="2" [(ngModel)]="form.notes" [disabled]="!canEdit()"></textarea>
            </div>
            @if (canEdit()) {
              <div class="actions span-2">
                @if (!isNew()) {
                  <button type="button" class="btn btn-secondary btn-sm" (click)="archiveDialog.showModal()">Archive</button>
                }
                <button type="submit" class="btn btn-primary btn-sm">Save Class</button>
              </div>
            }
          </form>
        </section>

        <section class="card">
          <h2>Learners in this class ({{ detail()?.learners?.length || 0 }})</h2>
          <div class="table-wrapper list-scroll" tabindex="0" role="region" aria-label="Learners in class">
            <table class="data-table">
              <thead><tr><th>Name</th><th>Guardian</th><th>Phone</th></tr></thead>
              <tbody>
                @if (!detail()?.learners?.length) {
                  <tr><td colspan="3" class="empty-cell">No active learners enrolled.</td></tr>
                } @else {
                  @for (l of detail()!.learners; track l.id) {
                    <tr class="click-row" (click)="openLearner(l.id)">
                      <th>{{ l.first_name }} {{ l.last_name }}</th>
                      <td>{{ l.guardian_name }}</td>
                      <td>{{ l.guardian_phone }}</td>
                    </tr>
                  }
                }
              </tbody>
            </table>
          </div>
        </section>
      </div>

      <dialog #archiveDialog aria-labelledby="c-arch-title">
        <div class="dialog-body">
          <h1 id="c-arch-title">Archive class {{ form.code }}?</h1>
          <p>Only empty classes with no active learners can be archived.</p>
          <div class="dialog-actions">
            <button type="button" class="btn btn-secondary" autofocus (click)="archiveDialog.close()">Cancel</button>
            <button type="button" class="btn btn-danger" (click)="confirmArchive()">Archive Class</button>
          </div>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 0.85rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.7rem; font-size: 1.02rem; color: var(--plum-900); }
    .subtitle { margin: 0.1rem 0 0; color: var(--ink-500); font-size: 0.85rem; }
    .head-actions { display: flex; gap: 0.45rem; }
    .split-layout { display: grid; grid-template-columns: 1.1fr 0.95fr 0.95fr; gap: 0.85rem; align-items: start; }
    .list-pane { display: flex; flex-direction: column; gap: 0.6rem; }
    .search-input { width: 100%; min-height: 34px; padding: 0.3rem 0.6rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); }
    .list-scroll { max-height: 66vh; }
    .click-row { cursor: pointer; }
    .click-row.selected { background: var(--plum-100); }
    .empty-cell { text-align: center; color: var(--ink-500); padding: 1.2rem; }
    .form-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 0.65rem; }
    .span-2 { grid-column: 1 / -1; }
    .actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
    .dialog-body { padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
    .dialog-body h1 { font-size: 1.1rem; }
    .dialog-body p { margin: 0; color: var(--ink-600); }
    .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
  `,
})
export class ClassesComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  @ViewChild('archiveDialog') archiveDialog?: ElementRef<HTMLDialogElement>;

  readonly classes = signal<ClassListItem[]>([]);
  readonly lists = signal<AdminLists | null>(null);
  readonly detail = signal<ClassDetail | null>(null);
  readonly selectedId = signal<number | null>(null);
  readonly isNew = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);
  search = '';
  form = { code: '', grade_id: 0, stream: '', class_teacher_id: null as number | null, room: '', notes: '' };

  readonly canEdit = computed(() => {
    const r = this.state.user()?.role;
    return r === 'admin' || r === 'office';
  });

  async ngOnInit(): Promise<void> {
    try {
      this.lists.set(await this.api.adminListsGet());
      await this.loadList();
      const qId = Number(this.route.snapshot.queryParamMap.get('id'));
      if (qId) {
        await this.selectClass(qId);
      } else if (this.classes().length) {
        await this.selectClass(this.classes()[0].id);
      }
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadList(): Promise<void> {
    this.classes.set(await this.api.classesList(this.search || undefined));
  }

  async selectClass(id: number): Promise<void> {
    this.isNew.set(false);
    this.selectedId.set(id);
    this.error.set(null);
    this.notice.set(null);
    try {
      const d = await this.api.classGetDetail(id);
      this.detail.set(d);
      this.form = {
        code: d.class.code,
        grade_id: d.class.grade_id,
        stream: d.class.stream,
        class_teacher_id: d.class.class_teacher_id,
        room: d.class.room,
        notes: d.class.notes,
      };
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  startNew(): void {
    this.isNew.set(true);
    this.selectedId.set(null);
    this.detail.set(null);
    this.form = { code: '', grade_id: this.lists()?.grades[0]?.id || 0, stream: '', class_teacher_id: null, room: '', notes: '' };
  }

  async save(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      const id = await this.api.classSave({ id: this.isNew() ? null : this.selectedId(), ...this.form });
      await this.loadList();
      await this.selectClass(id);
      await this.state.refreshShell();
      this.notice.set('Class saved.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async confirmArchive(): Promise<void> {
    const id = this.selectedId();
    if (!id) return;
    this.archiveDialog?.nativeElement.close();
    try {
      await this.api.classArchive(id);
      await this.loadList();
      await this.state.refreshShell();
      this.notice.set('Class archived.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  openLearner(learnerId: number): void {
    void this.router.navigate(['/learners'], { queryParams: { id: learnerId } });
  }

  async exportAs(format: 'csv' | 'xlsx'): Promise<void> {
    const dest = await this.api.saveExportFile('skulli-classes', format);
    if (!dest) return;
    try {
      const count = await this.api.exportList('classes', format, dest, this.search || undefined);
      this.notice.set(`Exported ${count} classes to ${dest}.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }
}
