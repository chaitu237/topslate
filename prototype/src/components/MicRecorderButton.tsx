import { useEffect, useRef, useState } from 'react';
import { Loader2, Mic, Square } from 'lucide-react';

interface MicRecorderButtonProps {
  label?: string;
  ariaLabel?: string;
  onTranscribed: (transcript: string) => void;
  onError?: (message: string) => void;
}

export function MicRecorderButton({
  label = 'Record Mic',
  ariaLabel,
  onTranscribed,
  onError,
}: MicRecorderButtonProps) {
  const [isRecording, setIsRecording] = useState<boolean>(false);
  const [isTranscribing, setIsTranscribing] = useState<boolean>(false);
  const [elapsedSec, setElapsedSec] = useState<number>(0);

  const recorderRef = useRef<MediaRecorder | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const chunksRef = useRef<BlobPart[]>([]);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearInterval(timerRef.current);
      }
      if (recorderRef.current && recorderRef.current.state !== 'inactive') {
        try {
          recorderRef.current.stop();
        } catch {
          // Ignore unmount stop errors
        }
      }
      streamRef.current?.getTracks().forEach((t) => t.stop());
    };
  }, []);

  const stopTracksAndTimer = () => {
    if (timerRef.current !== null) {
      window.clearInterval(timerRef.current);
      timerRef.current = null;
    }
    streamRef.current?.getTracks().forEach((t) => t.stop());
    streamRef.current = null;
  };

  const handleToggleRecording = async () => {
    if (isTranscribing) return;

    if (isRecording && recorderRef.current) {
      setIsRecording(false);
      recorderRef.current.stop();
      return;
    }

    if (
      typeof navigator === 'undefined' ||
      !navigator.mediaDevices ||
      typeof navigator.mediaDevices.getUserMedia !== 'function'
    ) {
      onError?.('Microphone capture is not supported in this browser environment.');
      return;
    }

    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      streamRef.current = stream;

      const preferredMimes = ['audio/webm;codecs=opus', 'audio/webm', 'audio/mp4'];
      const chosenMime =
        preferredMimes.find(
          (m) => typeof MediaRecorder !== 'undefined' && MediaRecorder.isTypeSupported(m)
        ) || '';

      const recorder = chosenMime
        ? new MediaRecorder(stream, { mimeType: chosenMime })
        : new MediaRecorder(stream);

      chunksRef.current = [];
      recorder.ondataavailable = (ev) => {
        if (ev.data && ev.data.size > 0) {
          chunksRef.current.push(ev.data);
        }
      };

      recorder.onstop = async () => {
        const mimeType = recorder.mimeType || chosenMime || 'audio/webm';
        stopTracksAndTimer();

        if (chunksRef.current.length === 0) {
          onError?.('No microphone audio frames were captured.');
          return;
        }

        setIsTranscribing(true);
        try {
          const blob = new Blob(chunksRef.current, { type: mimeType });
          const base64Audio = await new Promise<string>((resolve, reject) => {
            const reader = new FileReader();
            reader.onload = () => {
              const raw = String(reader.result || '');
              const comma = raw.indexOf(',');
              resolve(comma >= 0 ? raw.slice(comma + 1) : raw);
            };
            reader.onerror = () => reject(new Error('Failed to encode recorded audio.'));
            reader.readAsDataURL(blob);
          });

          const resp = await fetch('/api/audio/transcribe', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              base64Audio,
              mimeType: mimeType.split(';')[0] || 'audio/webm',
            }),
          });
          const data = await resp.json();
          if (!resp.ok) {
            throw new Error(data.error || 'Microphone transcription failed.');
          }

          const transcript = String(data.transcript || '').trim();
          if (!transcript) {
            onError?.('No speech detected in microphone recording.');
            return;
          }
          onTranscribed(transcript);
        } catch (err) {
          onError?.(
            err instanceof Error ? err.message : 'Unable to transcribe microphone audio.'
          );
        } finally {
          setIsTranscribing(false);
          setElapsedSec(0);
        }
      };

      recorderRef.current = recorder;
      recorder.start();
      setElapsedSec(0);
      setIsRecording(true);
      timerRef.current = window.setInterval(() => {
        setElapsedSec((prev) => prev + 1);
      }, 1000);
    } catch (err) {
      stopTracksAndTimer();
      setIsRecording(false);
      onError?.(
        err instanceof Error && err.message
          ? `Microphone access unavailable: ${err.message}`
          : 'Microphone permission denied or no audio input device found.'
      );
    }
  };

  const formattedTimer = `${String(Math.floor(elapsedSec / 60)).padStart(2, '0')}:${String(
    elapsedSec % 60
  ).padStart(2, '0')}`;

  return (
    <button
      type="button"
      onClick={() => void handleToggleRecording()}
      disabled={isTranscribing}
      aria-label={ariaLabel || label}
      aria-pressed={isRecording}
      className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium rounded-md border transition-colors whitespace-nowrap shrink-0 ${
        isRecording
          ? 'bg-red-950/60 border-red-500/70 text-red-200'
          : 'bg-[#0B0E14] border-[#1E2636] text-slate-300 hover:border-amber-400/60 hover:text-slate-100'
      } disabled:opacity-50`}
    >
      {isTranscribing ? (
        <>
          <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />
          <span>Transcribing...</span>
        </>
      ) : isRecording ? (
        <>
          <Square className="w-3 h-3 fill-current" aria-hidden="true" />
          <span className="font-mono tabular-nums">Stop ({formattedTimer})</span>
        </>
      ) : (
        <>
          <Mic className="w-3.5 h-3.5" aria-hidden="true" />
          <span>{label}</span>
        </>
      )}
    </button>
  );
}
