import type { PickedReport } from "./ComposerMenu";
import type { PickedImage } from "./useRoomImages";

interface Props {
  images: PickedImage[];
  report?: PickedReport;
  disabled: boolean;
  onRemoveImage: (key: number) => void;
  onRemoveReport: () => void;
}

/** Ảnh và báo cáo đã chọn, hiện phía trên ô nhập. */
export function ComposerChips({ images, report, disabled, onRemoveImage, onRemoveReport }: Props) {
  if (images.length === 0 && !report) return null;
  return (
    <div className="tm-chips">
      {images.map((i) => (
        <span className="tm-att" key={i.key}>
          <img src={i.preview} alt="" />
          <span>Ảnh: {i.file.name}</span>
          <button type="button" className="tm-x" aria-label={`Bỏ ảnh ${i.file.name}`} disabled={disabled} onClick={() => onRemoveImage(i.key)}>×</button>
        </span>
      ))}
      {report && (
        <span className="tm-att">
          <span>Báo cáo: {report.title}.html{report.branch && ` (⎇ ${report.branch})`}</span>
          <button type="button" className="tm-x" aria-label="Bỏ báo cáo" disabled={disabled} onClick={onRemoveReport}>×</button>
        </span>
      )}
    </div>
  );
}
