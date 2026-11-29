"use client";
import { useState } from "react";
import {
  activeCount,
  dateLabel,
  dateWindows,
  emptyFilter,
  subtaskFilters,
  validateFilter,
  type DateFilter,
  type IssueFilter,
  type SubtaskFilter,
} from "../lib/filters";
import { statusLabels, type Status } from "../lib/model";
import { Dialog } from "./dialog";
import { Icon, StatusIcon } from "./icons";
import { Notice } from "./notice";

/** A short summary for a filter trigger: its completed window or rule count. */
export function filterSummary(filter: IssueFilter) {
  const count = activeCount(filter);
  return filter.completed.window !== "Any" && count === 1
    ? dateLabel(filter.completed.window)
    : count
      ? `${count} ${count === 1 ? "filter" : "filters"}`
      : "All time";
}

/** The column control: shows its window or rule count, and issues it hides. */
export function ColumnFilterButton({
  status,
  filter,
  hidden,
  onChange,
}: {
  status: Status;
  filter: IssueFilter;
  hidden: number;
  onChange: (filter: IssueFilter) => void;
}) {
  const [open, setOpen] = useState(false);
  const active = activeCount(filter) > 0;
  return (
    <>
      <button
        type="button"
        className={`column-filter${active ? " active" : ""}`}
        aria-label={`${statusLabels[status]} filters: ${filterSummary(filter)}${hidden ? `, ${hidden} hidden` : ""}`}
        onClick={() => setOpen(true)}
      >
        <Icon name="filter" size={12} />
        <span>{filterSummary(filter)}</span>
        {hidden > 0 && (
          <span className="column-filter-hidden">· {hidden} hidden</span>
        )}
      </button>
      {open && (
        <FilterDialog
          status={status}
          filter={filter}
          onApply={(next) => {
            onChange(next);
            setOpen(false);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}

/**
 * Fields form a draft until Apply; Cancel, Escape, or the close button discard it.
 * `status` identifies a column panel; without it the panel filters the page.
 */
export function FilterDialog({
  status,
  filter,
  onApply,
  onClose,
}: {
  status?: Status;
  filter: IssueFilter;
  onApply: (filter: IssueFilter) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(filter);
  const [estimates, setEstimates] = useState(() =>
    [filter.estimateMin, filter.estimateMax].map((n) =>
      n === null ? "" : String(n),
    ),
  );
  const [error, setError] = useState("");
  const set = (change: Partial<IssueFilter>) => {
    setDraft({ ...draft, ...change });
    setError("");
  };
  const apply = () => {
    const bounds: (number | null)[] = [];
    for (const text of estimates) {
      const value = text.trim();
      if (!value) bounds.push(null);
      else if (/^\d+$/.test(value) && Number(value) <= 4294967295)
        bounds.push(Number(value));
      else {
        setError("Estimate bounds must be positive whole numbers or zero.");
        return;
      }
    }
    const next = { ...draft, estimateMin: bounds[0], estimateMax: bounds[1] };
    const invalid = validateFilter(next);
    if (invalid) setError(invalid);
    else onApply(next);
  };
  return (
    <Dialog
      title={status ? `${statusLabels[status]} filters` : "Advanced filters"}
      titleContext={status && <StatusIcon status={status} />}
      onClose={onClose}
    >
      <form
        className="simple-form filter-form"
        onSubmit={(e) => {
          e.preventDefault();
          apply();
        }}
      >
        <div className="simple-form-body">
          <p className="muted filter-scope">
            {status
              ? "Applies to this column in the current view"
              : "A focused view of your issues"}
          </p>
          <fieldset className="filter-section">
            <legend>
              Dates <span className="filter-hint">Local timezone</span>
            </legend>
            <div className="filter-pair">
              <DateField
                label="Created"
                value={draft.created}
                onChange={(created) => set({ created })}
              />
              <DateField
                label="Completed"
                value={draft.completed}
                onChange={(completed) => set({ completed })}
              />
            </div>
          </fieldset>
          <fieldset className="filter-section">
            <legend>Details</legend>
            <div className="filter-pair">
              <BoolField
                label="Starred"
                value={draft.starred}
                yes="Starred"
                no="Not starred"
                onChange={(starred) => set({ starred })}
              />
              <BoolField
                label="Pictures"
                value={draft.pictures}
                yes="Has pictures"
                no="No pictures"
                onChange={(pictures) => set({ pictures })}
              />
              <label>
                Subtasks
                <select
                  value={draft.subtasks}
                  onChange={(e) =>
                    set({ subtasks: e.target.value as SubtaskFilter })
                  }
                >
                  {subtaskFilters.map(([value, text]) => (
                    <option key={value} value={value}>
                      {text}
                    </option>
                  ))}
                </select>
              </label>
              <div className="filter-field">
                <span>Estimate</span>
                <div className="filter-range">
                  {["Min", "Max"].map((bound, i) => (
                    <input
                      key={bound}
                      aria-label={`${bound} estimate`}
                      placeholder={bound}
                      inputMode="numeric"
                      value={estimates[i]}
                      onChange={(e) => {
                        const next = [...estimates];
                        next[i] = e.target.value;
                        setEstimates(next);
                        setError("");
                      }}
                    />
                  ))}
                </div>
              </div>
            </div>
          </fieldset>
          {error && <Notice tone="error" message={error} />}
        </div>
        <footer className="dialog-footer">
          <div className="editor-utilities">
            <button
              type="button"
              className="text-button"
              onClick={() => {
                setDraft(emptyFilter());
                setEstimates(["", ""]);
                setError("");
              }}
            >
              {status ? "Show all" : "Clear"}
            </button>
          </div>
          <div className="dialog-actions">
            <button type="button" onClick={onClose}>
              Cancel
            </button>
            <button className="primary">Apply</button>
          </div>
        </footer>
      </form>
    </Dialog>
  );
}

function DateField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: DateFilter;
  onChange: (value: DateFilter) => void;
}) {
  return (
    <div className="filter-field">
      <label>
        {label}
        <select
          value={value.window}
          onChange={(e) =>
            onChange({
              ...value,
              window: e.target.value as DateFilter["window"],
            })
          }
        >
          {dateWindows.map(([window, text]) => (
            <option key={window} value={window}>
              {text}
            </option>
          ))}
        </select>
      </label>
      {value.window === "Custom" && (
        <div className="filter-range">
          {(["from", "through"] as const).map((end) => (
            <input
              key={end}
              type="date"
              aria-label={`${label} ${end}`}
              value={value[end]}
              onChange={(e) => onChange({ ...value, [end]: e.target.value })}
            />
          ))}
        </div>
      )}
    </div>
  );
}

function BoolField({
  label,
  value,
  yes,
  no,
  onChange,
}: {
  label: string;
  value: boolean | null;
  yes: string;
  no: string;
  onChange: (value: boolean | null) => void;
}) {
  return (
    <label>
      {label}
      <select
        value={value === null ? "" : String(value)}
        onChange={(e) =>
          onChange(e.target.value === "" ? null : e.target.value === "true")
        }
      >
        <option value="">Any</option>
        <option value="true">{yes}</option>
        <option value="false">{no}</option>
      </select>
    </label>
  );
}
