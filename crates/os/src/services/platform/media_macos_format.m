// AVFoundation/VideoToolbox movie decoding (macOS), format half: the shared error writer and the
// codec a format description names. A codec the host does not decode is refused by name.

#import "media_macos_internal.h"

void psxrs_write_error(char *error, size_t capacity, NSString *message) {
    if (error == NULL || capacity == 0) return;
    NSData *data = [message dataUsingEncoding:NSUTF8StringEncoding];
    size_t kept = data.length < capacity - 1 ? data.length : capacity - 1;
    memcpy(error, data.bytes, kept);
    error[kept] = '\0';
}

const char *psxrs_codec_name(CMFormatDescriptionRef format) {
    static char name[8];
    FourCharCode code = CMFormatDescriptionGetMediaSubType(format);
    name[0] = (char)((code >> 24) & 0xff);
    name[1] = (char)((code >> 16) & 0xff);
    name[2] = (char)((code >> 8) & 0xff);
    name[3] = (char)(code & 0xff);
    name[4] = '\0';
    return name;
}

FourCharCode psxrs_codec_refused(CMFormatDescriptionRef format) {
    FourCharCode code = CMFormatDescriptionGetMediaSubType(format);
    if (code == kCMVideoCodecType_H264) return 0;
    if (code == kAudioFormatMPEG4AAC || code == kAudioFormatLinearPCM) return 0;
    return code;
}
