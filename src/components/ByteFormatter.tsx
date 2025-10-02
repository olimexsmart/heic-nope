
export const ByteFormatter = ({bytes, decimals}: {bytes: number, decimals: number}) => {
  if (bytes === 0) return '0 Bytes';

  const k = 1024;
  const dm = decimals < 0 ? 0 : decimals;
  const sizes = ['Bytes', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));

  return (
    <span>{parseFloat((bytes / Math.pow(k, i)).toFixed(dm)) + ' ' + sizes[i]}</span>
  )
}