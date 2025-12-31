interface DiffViewProps {
  original: string;
  optimized: string;
}

type DiffPart = {
  type: 'removed' | 'added' | 'unchanged';
  word: string;
};

function computeWordDiff(original: string, optimized: string): DiffPart[] {
  const originalWords = original.trim().split(/\s+/);
  const optimizedWords = optimized.trim().split(/\s+/);

  const diff: DiffPart[] = [];
  let i = 0;
  let j = 0;

  while (i < originalWords.length || j < optimizedWords.length) {
    if (i >= originalWords.length) {
      diff.push({ type: 'added', word: optimizedWords[j] });
      j++;
    } else if (j >= optimizedWords.length) {
      diff.push({ type: 'removed', word: originalWords[i] });
      i++;
    } else if (originalWords[i] === optimizedWords[j]) {
      diff.push({ type: 'unchanged', word: originalWords[i] });
      i++;
      j++;
    } else {
      const foundInOptimized = optimizedWords.slice(j).indexOf(originalWords[i]);
      const foundInOriginal = originalWords.slice(i).indexOf(optimizedWords[j]);

      if (foundInOptimized !== -1 && (foundInOriginal === -1 || foundInOptimized < foundInOriginal)) {
        for (let k = 0; k < foundInOptimized; k++) {
          diff.push({ type: 'added', word: optimizedWords[j + k] });
        }
        j += foundInOptimized;
      } else if (foundInOriginal !== -1) {
        for (let k = 0; k < foundInOriginal; k++) {
          diff.push({ type: 'removed', word: originalWords[i + k] });
        }
        i += foundInOriginal;
      } else {
        diff.push({ type: 'removed', word: originalWords[i] });
        diff.push({ type: 'added', word: optimizedWords[j] });
        i++;
        j++;
      }
    }
  }

  return diff;
}

export function DiffView({ original, optimized }: DiffViewProps) {
  if (!original || !optimized) {
    return null;
  }

  const diff = computeWordDiff(original, optimized);

  return (
    <div className="diff-view">
      <div className="diff-content">
        {diff.map((part, index) => (
          <span key={index} className={`diff-${part.type}`}>
            {part.word}{' '}
          </span>
        ))}
      </div>
    </div>
  );
}
